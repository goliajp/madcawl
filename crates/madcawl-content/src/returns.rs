//! When a content process gives the engine's free memory back to the
//! system, now that the allocator's own thread is held
//! (`madcawl_js_jsc::hold_memory_returns`): at the end of a turn that
//! used the engine, at most once a `GAP` while script keeps working, and
//! every time a page goes quiet or closes. Each return rides a wake the
//! page's own work caused, so the process wakes for nothing else. Script
//! that runs long within one turn gives memory back as it runs
//! (`madcawl_js_jsc`), and the memory cap gives memory back itself
//! before it judges the footprint (`main.rs`).

use std::sync::Mutex;
use std::time::{Duration, Instant};

const GAP: Duration = Duration::from_secs(1);

/// When memory last went back, across the process's pages.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// The engine has just run for a page whose script next has work in
/// `next`, `None` for no work or a page that closed.
pub(crate) fn after_use(next: Option<Duration>) {
    let now = Instant::now();
    let mut last = LAST.lock().expect("no panic while held");
    if should_return(now, *last, next) {
        madcawl_js_jsc::return_memory();
        *last = Some(now);
    }
}

/// Whether to give memory back now: the page goes quiet for a `GAP` or
/// longer, or the last return is a `GAP` old.
fn should_return(now: Instant, last: Option<Instant>, next: Option<Duration>) -> bool {
    next.is_none_or(|d| d >= GAP) || last.is_none_or(|t| now.duration_since(t) >= GAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_page_returns_once_a_gap_and_a_quiet_one_every_time() {
        let t = Instant::now();
        let busy = Some(Duration::from_millis(16));
        assert!(should_return(t, None, busy), "the first use");
        assert!(!should_return(t + Duration::from_millis(500), Some(t), busy));
        assert!(should_return(t + GAP, Some(t), busy));
        assert!(should_return(t + Duration::from_millis(10), Some(t), None), "going quiet");
        assert!(should_return(t + Duration::from_millis(10), Some(t), Some(GAP)), "next work a gap away");
    }
}
