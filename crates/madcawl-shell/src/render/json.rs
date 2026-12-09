//! The JSON a render writes beside its images.

use std::fmt::Write as _;
use std::time::Duration;

use super::boxes::ElementBox;

/// What a render found, for its JSON.
pub struct Report {
    /// The trimmed page in CSS px, and in device pixels
    pub width: f32,
    pub height: f32,
    pub device: (usize, usize),
    pub scale: f32,
    pub viewport_width: f32,
    /// How far down the page's fragments reach, in CSS px, before trimming
    pub page_height: f32,
    /// The page was taller than a bitmap holds and was cut
    pub cut: bool,
    pub margin: f32,
    /// Where the trimmed page's top left was on the page, in CSS px
    pub offset: (f32, f32),
    pub times: Vec<(&'static str, Duration)>,
    pub cpu: Duration,
    pub boxes: Vec<ElementBox>,
}

/// A number with at most two decimals and no trailing zeros.
fn num(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn ms(d: Duration) -> String {
    format!("{:.3}", d.as_secs_f64() * 1e3)
}

/// `s` as a JSON string literal.
fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn element(b: &ElementBox) -> String {
    let mut s = format!(
        "{{\"tag\": \"{}\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}",
        b.tag,
        num(b.x),
        num(b.y),
        num(b.w),
        num(b.h)
    );
    let key = if b.tag == "a" { "href" } else { "src" };
    if let Some(u) = &b.url {
        let _ = write!(s, ", \"{key}\": {}", string(u));
    }
    if let Some(a) = &b.alt {
        let _ = write!(s, ", \"alt\": {}", string(a));
    }
    if b.tag == "img" {
        let _ = write!(s, ", \"decoded\": {}", b.natural.is_some());
        if let Some((w, h)) = b.natural {
            let _ = write!(s, ", \"natural_width\": {w}, \"natural_height\": {h}");
        }
    }
    s.push('}');
    s
}

/// The report as JSON, each box on a line of its own.
pub fn json(r: &Report) -> String {
    let mut s = String::from("{\n");
    let _ = writeln!(
        s,
        "\"width\": {}, \"height\": {},",
        num(r.width),
        num(r.height)
    );
    let _ = writeln!(
        s,
        "\"device_width\": {}, \"device_height\": {}, \"scale\": {},",
        r.device.0,
        r.device.1,
        num(r.scale)
    );
    let _ = writeln!(
        s,
        "\"viewport_width\": {}, \"page_height\": {}, \"cut\": {},",
        num(r.viewport_width),
        num(r.page_height),
        r.cut
    );
    let _ = writeln!(
        s,
        "\"margin\": {}, \"offset_x\": {}, \"offset_y\": {},",
        num(r.margin),
        num(r.offset.0),
        num(r.offset.1)
    );
    let times: Vec<String> = r
        .times
        .iter()
        .map(|(k, d)| format!("\"{k}\": {}", ms(*d)))
        .collect();
    let _ = writeln!(s, "\"time_ms\": {{{}}},", times.join(", "));
    let _ = writeln!(s, "\"cpu_ms\": {},", ms(r.cpu));
    s.push_str("\"boxes\": [");
    for (i, b) in r.boxes.iter().enumerate() {
        s.push_str(if i == 0 { "\n" } else { ",\n" });
        s.push_str(&element(b));
    }
    s.push_str(if r.boxes.is_empty() {
        "]\n}\n"
    } else {
        "\n]\n}\n"
    });
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_numbers_are_valid_json() {
        assert_eq!(string("a\"b\\c\u{1}\n"), r#""a\"b\\c\u0001\n""#);
        assert_eq!(num(12.0), "12");
        assert_eq!(num(12.5), "12.5");
        assert_eq!(num(-0.001), "0");
        assert_eq!(num(1.23456), "1.23");
    }
}
