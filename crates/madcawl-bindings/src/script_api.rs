//! What the embedder calls to hand script sources in (`scripts.rs`) and
//! to learn how far the document's loading is.

use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::event_loop::Task;
use crate::host::DomHost;
use crate::parse::Loader;
use crate::scripts::ScriptTask;

impl<E: Engine> DomHost<E> {
    /// Fetch external scripts with `loader`, at once, instead of handing
    /// out requests.
    pub fn set_loader(&mut self, loader: Loader) {
        self.scripts.loader = Some(loader);
    }

    /// The script sources to fetch since the last call: an id, and the
    /// `src` value as written.
    pub fn take_script_requests(&mut self) -> Vec<(u64, DomString)> {
        std::mem::take(&mut self.scripts.requests)
    }

    /// The source of request `id` arrived as `text`, or the fetch failed
    /// (`None`): a task runs what that lets run. A request no element
    /// waits on any more is ignored.
    pub fn script_fetched(&mut self, id: u64, text: Option<DomString>) {
        let Some(p) = self.scripts.pending.get_mut(&id) else { return };
        if p.result.is_some() {
            return;
        }
        p.result = Some(text);
        self.event_loop.tasks.push_back(Task::Script(ScriptTask::Fetched(id)));
    }

    /// Nanoseconds until the window has something to run: 0 with a task
    /// or a source request waiting, else the next timer's, if any.
    pub fn next_work_in(&self) -> Option<u64> {
        let asked = !self.scripts.requests.is_empty() || !self.frames.requests.is_empty() || !self.fetches.requests.is_empty() || self.css.markup.has_requests();
        if asked || !self.event_loop.tasks.is_empty() {
            return Some(0);
        }
        self.event_loop.next_due_in()
    }

    /// How many script sources are awaited.
    pub fn scripts_pending(&self) -> usize {
        self.scripts.pending.values().filter(|p| p.result.is_none()).count()
    }

    /// Whether the document has loaded: its `load` event fired.
    pub fn is_loaded(&self) -> bool {
        self.scripts.phase == crate::scripts::Phase::Complete
    }
}
