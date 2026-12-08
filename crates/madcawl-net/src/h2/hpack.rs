//! A header block decoded one field at a time, so the decoded list can
//! be measured as it grows. `grpcx-h2` decodes a whole block into one
//! list; a block of one-byte references to a 4 KiB table entry would
//! decode to some four thousand times its size before anyone could look.
//! Fed one field's bytes at a time, it decodes at most one field per call,
//! and the table it keeps stays in step with the server's.

use grpcx_h2::hpack::{DynamicTable, decode_header_block};

/// What a header block came to.
pub enum Block {
    Fields(Vec<(String, Vec<u8>)>),
    /// the decoded list passed the limit; the table was kept in step
    TooLarge,
}

/// The block could not be decoded: the table is out of step with the
/// server's, which ends the connection (COMPRESSION_ERROR).
#[derive(Debug)]
pub struct Corrupt;

/// Skips a prefixed integer (RFC 7541 §5.1) whose first byte is
/// `buf[at]`, returning its value and where it ends.
fn int(buf: &[u8], at: usize, prefix: u8) -> Result<(u64, usize), Corrupt> {
    let max = (1u16 << prefix) as u64 - 1;
    let first = u64::from(*buf.get(at).ok_or(Corrupt)?) & max;
    if first < max {
        return Ok((first, at + 1));
    }
    let mut value = max;
    for (i, &b) in buf.iter().enumerate().skip(at + 1).take(8) {
        value += u64::from(b & 0x7f) << (7 * (i - at - 1));
        if b & 0x80 == 0 {
            return Ok((value, i + 1));
        }
    }
    Err(Corrupt)
}

/// Skips a string literal starting at `at`.
fn string(buf: &[u8], at: usize) -> Result<usize, Corrupt> {
    let (len, at) = int(buf, at, 7)?;
    let end = at.checked_add(usize::try_from(len).map_err(|_| Corrupt)?).ok_or(Corrupt)?;
    if end > buf.len() {
        return Err(Corrupt);
    }
    Ok(end)
}

/// Where the field representation starting at `at` ends.
fn field_end(buf: &[u8], at: usize) -> Result<usize, Corrupt> {
    let b = buf[at];
    if b & 0x80 != 0 {
        return Ok(int(buf, at, 7)?.1);
    }
    if b & 0xe0 == 0x20 {
        return Ok(int(buf, at, 5)?.1);
    }
    let prefix = if b & 0x40 != 0 { 6 } else { 4 };
    let (index, mut at) = int(buf, at, prefix)?;
    if index == 0 {
        at = string(buf, at)?;
    }
    string(buf, at)
}

/// Decodes `block` into `table`'s fields, stopping the list (not the
/// decoding) once its RFC 9113 §6.5.2 size, each field's name and value
/// plus 32, passes `limit`.
pub fn decode(block: &[u8], table: &mut DynamicTable, limit: usize) -> Result<Block, Corrupt> {
    let mut fields = Vec::new();
    let mut size = 0usize;
    let mut over = false;
    let mut at = 0;
    let mut fields_seen = false;
    while at < block.len() {
        // a dynamic table size update may only open a block (RFC 7541 §4.2)
        let size_update = block[at] & 0xe0 == 0x20;
        if size_update && fields_seen {
            return Err(Corrupt);
        }
        fields_seen |= !size_update;
        let end = field_end(block, at)?;
        let one = decode_header_block(&block[at..end], table).map_err(|_| Corrupt)?;
        at = end;
        for (name, value) in one {
            size = size.saturating_add(name.len() + value.len() + 32);
            over |= size > limit;
            if !over {
                fields.push((name, value));
            }
        }
    }
    Ok(if over { Block::TooLarge } else { Block::Fields(fields) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use grpcx_h2::hpack::encode_header_block;

    #[test]
    fn fields_decode_one_at_a_time_as_a_whole_block_does() {
        let fields: Vec<(String, Vec<u8>)> = vec![
            (":status".into(), b"200".to_vec()),
            ("content-type".into(), b"text/html".to_vec()),
            ("x-long".into(), vec![b'a'; 300]),
        ];
        let mut block = Vec::new();
        encode_header_block(&fields, &mut block);
        let mut table = DynamicTable::new(4096);
        let Ok(Block::Fields(got)) = decode(&block, &mut table, 1 << 16) else { panic!("decodes") };
        assert_eq!(got, fields);
        let mut table = DynamicTable::new(4096);
        assert!(matches!(decode(&block, &mut table, 100), Ok(Block::TooLarge)));
    }

    #[test]
    fn references_to_a_big_entry_stop_at_the_limit() {
        // one literal with incremental indexing of a 4000-byte value,
        // then 1000 one-byte references to it (index 62)
        let mut block = vec![0x40, 0x01, b'x', 0x7f];
        let (mut n, mut tail) = (4000u64 - 127, Vec::new());
        while n >= 128 {
            tail.push((n as u8 & 0x7f) | 0x80);
            n >>= 7;
        }
        tail.push(n as u8);
        block.extend_from_slice(&tail);
        block.extend(std::iter::repeat_n(b'v', 4000));
        block.extend(std::iter::repeat_n(0x80 | 62, 1000));
        let mut table = DynamicTable::new(4096);
        assert!(matches!(decode(&block, &mut table, 64 << 10), Ok(Block::TooLarge)));
    }

    #[test]
    fn a_table_size_update_only_opens_a_block() {
        let mut table = DynamicTable::new(4096);
        assert!(matches!(decode(&[0x3f, 0xe1, 0x1f, 0x88], &mut table, 1 << 16), Ok(Block::Fields(_))));
        let mut table = DynamicTable::new(4096);
        assert!(decode(&[0x88, 0x3f, 0xe1, 0x1f], &mut table, 1 << 16).is_err());
    }

    #[test]
    fn a_cut_field_is_corrupt() {
        let mut table = DynamicTable::new(4096);
        assert!(decode(&[0x40, 0x05, b'a'], &mut table, 1 << 16).is_err());
        assert!(decode(&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff], &mut table, 1 << 16).is_err());
    }
}
