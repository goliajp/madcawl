//! What a page says through `console.error`, `warn`, `info` and `log`
//! shows in its request log beside the exceptions nothing caught, with
//! its level, an Error argument with its name, message and stack; of a
//! page that keeps calling them a turn keeps its first few there and
//! counts the rest.

mod common;

use std::net::TcpStream;

use common::{Host, open_at, respond, site};

const PAGE: &str = r#"<!doctype html><title>Console</title><p>console</p><script>
function render() { throw new TypeError('boom in render') }
try { render() } catch (x) { console.error('%o\n\nThe above error occurred in the <%s> component', x, 'App') }
console.warn('slow %d ms', 120, { a: 1 });
console.log('logged %s', 'here');
console.info('info', 2);
console.group('still there');
console.groupEnd();
</script>"#;

const NOISY: &str = r#"<!doctype html><title>Noisy</title><script>
for (let i = 0; i < 40; i++) console.warn('warn ' + i);
throw new Error('after the warnings');
</script>"#;

fn route(s: &mut TcpStream, path: &str, _: &str) -> bool {
    let page = match path {
        "/page" => PAGE,
        "/noisy" => NOISY,
        _ => return false,
    };
    respond(s, "200 OK", "Content-Type: text/html\r\n", page.as_bytes());
    true
}

fn log_of(h: &mut Host, url: &str) -> String {
    let (opened, error) = open_at(h, url);
    assert!(!error, "{opened}");
    let page = opened.split_whitespace().nth(1).unwrap().to_owned();
    h.call("requests", &format!(r#"{{"page":"{page}"}}"#))
}

#[test]
fn console_errors_and_warnings_show_in_the_request_log() {
    let origin = site(route);
    let mut h = Host::start();
    let log = log_of(&mut h, &format!("{origin}/page"));
    let error = log.lines().find(|l| l.starts_with("script: console.error: ")).unwrap_or_else(|| panic!("{log}"));
    assert!(error.contains("TypeError: boom in render  The above error occurred in the <App> component stack: render@"), "{error}");
    assert!(log.contains("script: console.warn: slow 120 ms {a: 1}"), "{log}");
    assert!(log.contains("script: console.log: logged here"), "{log}");
    assert!(log.contains("script: console.info: info 2"), "{log}");
    assert!(!log.contains("still there") && !log.contains("uncaught exception"), "{log}");
    let noisy = log_of(&mut h, &format!("{origin}/noisy"));
    let warns: Vec<&str> = noisy.lines().filter(|l| l.starts_with("script: console.warn: ")).collect();
    assert_eq!(warns.len(), 16, "{noisy}");
    assert!(warns[15].ends_with("warn 15") && warns[0].ends_with("warn 0"), "{noisy}");
    assert!(noisy.contains("script: notes: 24 more dropped"), "{noisy}");
    assert!(noisy.contains("script: uncaught exception: Error: after the warnings"), "{noisy}");
}
