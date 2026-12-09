use super::*;

#[test]
fn sniffs_each_format_by_its_first_bytes() {
    assert_eq!(sniff(b"\x89PNG\r\n\x1a\nrest"), Some(Format::Png));
    assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]), Some(Format::Jpeg));
    assert_eq!(sniff(b"GIF89a.."), Some(Format::Gif));
    assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(Format::Webp));
    assert_eq!(sniff(b"RIFF\0\0\0\0WAVE"), None);
    assert_eq!(sniff(b""), None);
}

#[test]
fn refuses_empty_and_oversized_before_decoding() {
    let l = Limits::default();
    assert_eq!(check(0, 5, l), Err(Error::Malformed));
    assert_eq!(check(16385, 1, l), Err(Error::TooLarge));
    assert_eq!(check(16384, 16384, l), Err(Error::TooLarge));
    assert_eq!(check(8192, 8192, l), Ok(()));
    // limits wide open: the byte count itself must still fit
    let open = Limits { max_side: u32::MAX, max_pixels: u64::MAX };
    assert_eq!(check(u32::MAX, u32::MAX, open), Err(Error::TooLarge));
    assert_eq!(check(1 << 31, 1 << 30, open), Err(Error::TooLarge));
    assert_eq!(check(1 << 12, 1 << 12, open), Ok(()));
}

#[test]
fn premultiplies_rounding_to_nearest() {
    assert_eq!(premultiply(255, 128, 0, 255), [0, 128, 255, 255]);
    assert_eq!(premultiply(255, 255, 255, 0), [0, 0, 0, 0]);
    assert_eq!(premultiply(200, 100, 50, 128), [25, 50, 100, 128]);
}
