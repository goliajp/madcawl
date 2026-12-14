//! A document's script evaluates media queries against the viewport its
//! page opened with, and gets `change` once the page is resized.

use std::time::{Duration, Instant};

use madcawl_dom::{Dom, NodeId};

const PAGE: &[u8] = b"<!doctype html><body><script>
const m = matchMedia('(max-width: 600px)');
document.body.textContent = m.media + '=' + m.matches;
m.onchange = (e) => { document.body.textContent += ' change:' + e.matches; };
</script>";

fn text(dom: &Dom, n: NodeId, out: &mut String) {
    if let Some(t) = dom.text(n) {
        let mut b = Vec::new();
        t.write_wtf8(&mut b);
        out.push_str(std::str::from_utf8(&b).unwrap());
    }
    for c in dom.children(n) {
        text(dom, c, out);
    }
}

fn shown(dom: &Dom) -> String {
    let mut s = String::new();
    text(dom, dom.document(), &mut s);
    s
}

#[test]
fn a_resize_reaches_the_scripts_media_queries() {
    let mut page = madcawl_content::open(PAGE, madcawl_bindings::Encoding::Utf8, "https://a.test/", None, None, (500.0, 800.0));
    let until = || Instant::now() + Duration::from_millis(50);
    assert!(page.run(100, until()).0, "the page loads");
    let mut dom = Dom::new();
    page.swap_dom(&mut dom);
    assert_eq!(shown(&dom), "(max-width: 600px)=true");
    page.resize((500.0, 900.0));
    page.resize((1000.0, 800.0));
    page.swap_dom(&mut dom);
    assert_eq!(page.run(100, until()).1, 1, "one task fires the change");
    page.swap_dom(&mut dom);
    assert_eq!(shown(&dom), "(max-width: 600px)=true change:false");
    page.close(&mut dom);
}
