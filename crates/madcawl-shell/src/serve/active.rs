//! A place among the host's open agent sessions. The session's thread
//! holds it for as long as it runs and gives it back as it ends, also
//! when it ends by a panic.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use super::Shared;

pub(super) struct Active(Arc<Shared>);

impl Active {
    /// A place for one more session; none when `max_sessions` are open.
    pub fn take(shared: &Arc<Shared>) -> Option<Active> {
        let max = shared.config.max_sessions;
        shared.active.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < max).then_some(n + 1)).ok()?;
        Some(Active(shared.clone()))
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        // the time first: a host counting no sessions must find it set
        *self.0.quiet_since.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        self.0.active.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::{AuditLog, Config};

    #[test]
    fn a_session_that_panics_gives_its_place_back() {
        let d = std::env::temp_dir().join(format!("mc-active-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut c = Config::new(d.join("s"));
        c.max_sessions = 1;
        let log = AuditLog::open(&d.join("audit.log")).unwrap();
        let s = Arc::new(Shared::new(c, log, None, "run".into(), None));
        let place = Active::take(&s).unwrap();
        assert!(Active::take(&s).is_none(), "one session open of one");
        let before = *s.quiet_since.lock().unwrap();
        let session = std::thread::spawn(move || {
            let _place = place;
            panic!("a session that fails");
        });
        assert!(session.join().is_err());
        assert_eq!(s.active.load(Ordering::SeqCst), 0, "the place is given back");
        assert!(*s.quiet_since.lock().unwrap() > before, "and the host counts its quiet from then");
        assert!(Active::take(&s).is_some(), "another session gets it");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
