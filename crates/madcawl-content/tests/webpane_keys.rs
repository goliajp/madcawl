//! Keys on a pane page reach its script: each key the display end sends
//! fires `keydown` at the document, whose listener counts them and shows
//! the count as a colour the pane then draws.

#[path = "../../madcawl-shell/tests/display_end/mod.rs"]
mod display_end;
mod common;

use std::net::TcpStream;

use madcawl_wire::display::released;
use madcawl_wire::input::Key;
use common::{respond, site};
use display_end::{Host, attach, display_end, open_pane};

const EXE: &str = env!("CARGO_BIN_EXE_madcawl-content");

const PAGE: &str = r#"<!doctype html><style>body{margin:0}</style>
<div id=b style="width:100px;height:100px;background:rgb(0,0,0)"></div><script>
var n = 0;
document.addEventListener('keydown', function () {
  n++;
  document.getElementById('b').setAttribute('style', 'width:100px;height:100px;background:rgb(' + n * 40 + ',0,0)');
});
</script>"#;

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    match path {
        "/keys" => respond(s, "200 OK", "Content-Type: text/html\r\n", PAGE.as_bytes()),
        _ => return false,
    }
    true
}

#[test]
fn keys_on_a_pane_page_reach_its_script() {
    let origin = site(route);
    let h = Host::start("keys", &["--net"]);
    let mut d = display_end(&h);
    let (_, ch) = open_pane(&mut d, &format!("{origin}/keys"), (200, 200), 100);
    let mut pane = attach(ch, (200, 200), 100, 2);
    let mut c = pane.commit(None);
    let red = |pane: &display_end::Pane, b: u32| pane.pixel(b as usize, 10, 10)[2];
    assert_eq!(red(&pane, c.buffer), 0, "no key yet");
    for k in ["a", "b", "c"] {
        pane.ch.send(&Key { key: k.into(), text: k.into(), mods: 0, repeat: false }.frame());
    }
    for _ in 0..3 {
        pane.ch.send(&released(c.seq));
        c = pane.commit(None);
        if red(&pane, c.buffer) == 120 {
            return;
        }
    }
    panic!("three keydowns were not counted: red is {}", red(&pane, c.buffer));
}
