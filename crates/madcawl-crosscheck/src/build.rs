//! A build of this tool running `dump` as a child process, asked for one page at a time.

use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::Duration;

use madcawl_crosscheck::model::Page;
use madcawl_crosscheck::wire::{Head, read_head, read_page};

/// A build running `dump`, its pages read on a thread of their own so that a page can be waited for with
/// a limit.
pub struct Build {
    bin: PathBuf,
    args: Vec<String>,
    timeout: Duration,
    pub head: Head,
    child: Child,
    input: Option<ChildStdin>,
    pages: Receiver<std::io::Result<Page>>,
    // why the last question could not be asked
    broken: Option<String>,
    // pages answered by this build and the ones it replaced
    answered: u64,
}

impl Build {
    pub fn start(bin: &Path, args: &[String], timeout: Duration) -> Result<Build, String> {
        let mut child = Command::new(bin)
            .arg("dump")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}", bin.display()))?;
        let input = child.stdin.take().expect("piped");
        let mut output = BufReader::new(child.stdout.take().expect("piped"));
        let head = match read_head(&mut output) {
            Ok(h) => h,
            Err(e) => {
                let _ = child.kill();
                let status = child.wait().map_err(|e| e.to_string())?;
                return Err(format!("{} did not start ({status}): {e}", bin.display()));
            }
        };
        let (tx, pages) = sync_channel(1);
        std::thread::spawn(move || {
            loop {
                let page = read_page(&mut output);
                let end = page.is_err();
                if tx.send(page).is_err() || end {
                    break;
                }
            }
        });
        Ok(Build {
            bin: bin.to_owned(),
            args: args.to_vec(),
            timeout,
            head,
            child,
            input: Some(input),
            pages,
            broken: None,
            answered: 0,
        })
    }

    pub fn ask(&mut self, path: &str) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        if let Err(e) = writeln!(input, "{path}").and_then(|_| input.flush()) {
            self.broken = Some(format!("the page could not be sent: {e}"));
        }
    }

    // the answer to the last question; a build that has died or not answered in time is stopped and
    // started again and the page is an error, unless it never answered a page: then the run stops
    pub fn answer(&mut self) -> Result<Page, String> {
        let why = match self.broken.take() {
            Some(why) => why,
            None => match self.pages.recv_timeout(self.timeout) {
                Ok(Ok(p)) => {
                    self.answered += 1;
                    return Ok(p);
                }
                Ok(Err(e)) => format!("the build stopped: {e}"),
                Err(RecvTimeoutError::Timeout) => {
                    format!("no answer in {} s", self.timeout.as_secs())
                }
                Err(RecvTimeoutError::Disconnected) => "the build stopped".to_owned(),
            },
        };
        if self.answered == 0 {
            return Err(format!(
                "{} failed on its first page: {why}",
                self.bin.display()
            ));
        }
        let _ = self.child.kill();
        let status = self.child.wait().map_err(|e| e.to_string())?;
        let answered = self.answered;
        *self = Build::start(&self.bin, &self.args, self.timeout)?;
        self.answered = answered;
        Ok(Page {
            error: Some(format!("{why} ({status})")),
            ..Page::default()
        })
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        // the end of its input ends `dump`
        self.input = None;
        let _ = self.child.wait();
    }
}
