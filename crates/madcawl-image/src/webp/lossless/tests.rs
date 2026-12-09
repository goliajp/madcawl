use super::bits::Bits;
use super::huffman::Code;
use super::DIST_CODES;
use crate::Error;

// values written least significant bit first, as VP8L reads them
fn pack(fields: &[(u32, u32)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut n = 0;
    for &(v, bits) in fields {
        for i in 0..bits {
            if n % 8 == 0 {
                out.push(0);
            }
            out[n / 8] |= (((v >> i) & 1) as u8) << (n % 8);
            n += 1;
        }
    }
    out
}

// a simple code: two symbols, both eight bits
fn simple_two(a: u32, b: u32) -> Vec<u8> {
    pack(&[(1, 1), (1, 1), (1, 1), (a, 8), (b, 8)])
}

#[test]
fn simple_code_symbols_past_the_alphabet_are_dropped() {
    let mut lens = Vec::new();
    let data = simple_two(200, 5);
    let mut br = Bits::new(&data);
    let code = Code::read(&mut br, DIST_CODES, &mut lens).expect("one symbol left");
    assert_eq!(code.decode(&mut br), Ok(5));
    assert_eq!(code.decode(&mut br), Ok(5));

    let data = simple_two(7, 39);
    let mut br = Bits::new(&data);
    assert!(Code::read(&mut br, DIST_CODES, &mut lens).is_ok());

    let data = simple_two(40, 255);
    let mut br = Bits::new(&data);
    assert_eq!(
        Code::read(&mut br, DIST_CODES, &mut lens).err(),
        Some(Error::Malformed)
    );
}
