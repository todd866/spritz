// The helper is a status signal only. Never consume Fn or start capture here.
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::{mpsc, Arc};
use std::time::Duration;

const STOPPED: u8 = 0;
const CHECKING: u8 = 1;
const FOUND: u8 = 2;
const ABSENT: u8 = 3;
const UNKNOWN: u8 = 4;

// Anchor to the executable, not a shell command mentioning the helper. Accept
// both --key Fn and --key=Fn, but not other modifiers or longer key names.
const HELPER: &str = r"^(/[^[:space:]]*/|/Applications/ChatGPT[^/]*/Contents/Resources/native/)?bare-modifier-monitor[[:space:]]+([^[:space:]]+[[:space:]]+)*--key(=|[[:space:]]+)Fn([[:space:]]|$)";

fn result(code: Option<i32>) -> u8 {
    match code {
        Some(0) => FOUND,
        Some(1) => ABSENT,
        _ => UNKNOWN,
    }
}

fn probe() -> u8 {
    let uid = unsafe { libc::getuid() };
    result(
        Command::new("/usr/bin/pgrep")
            .args(["-u", &uid.to_string(), "-f", HELPER])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()
            .and_then(|status| status.code()),
    )
}

fn interval(status: u8, retries: usize) -> Duration {
    // ChatGPT can launch several seconds before its helper after an update.
    let retry = [1, 2, 4, 8, 15, 30];
    Duration::from_secs(if status == ABSENT {
        retry.get(retries).copied().unwrap_or(60)
    } else {
        60
    })
}

#[derive(Default)]
struct State {
    generation: u64,
    status: u8,
    changed: bool,
}

pub struct ChatGptWatcher {
    state: Arc<Mutex<State>>,
    changes: mpsc::Sender<()>,
}

impl ChatGptWatcher {
    pub fn start() -> Self {
        Self::with_probe(probe)
    }

    fn with_probe(check: impl Fn() -> u8 + Send + 'static) -> Self {
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        let (changes, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut retries = 0;
            loop {
                let generation = {
                    let current = shared.lock().unwrap();
                    (current.status != STOPPED).then_some(current.generation)
                };
                let Some(generation) = generation else {
                    if rx.recv().is_err() {
                        break;
                    }
                    retries = 0;
                    continue;
                };
                // Never hold the lock during a process query. A stopped or relaunched
                // app invalidates the result even when the new status is also Checking.
                let next = check();
                {
                    let mut current = shared.lock().unwrap();
                    if current.generation != generation {
                        retries = 0;
                        continue;
                    }
                    current.changed |= current.status != next;
                    current.status = next;
                }
                match rx.recv_timeout(interval(next, retries)) {
                    Ok(()) => retries = 0,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        retries = if next == ABSENT {
                            retries.saturating_add(1)
                        } else {
                            0
                        };
                    }
                }
            }
        });
        Self { state, changes }
    }

    pub fn set_chatgpt_running(&self, running: bool) {
        let mut state = self.state.lock().unwrap();
        state.generation = state.generation.wrapping_add(1);
        state.status = if running { CHECKING } else { STOPPED };
        let _ = self.changes.send(());
    }

    pub fn is_running(&self) -> bool {
        self.state.lock().unwrap().status != STOPPED
    }

    pub fn take_change(&self) -> bool {
        std::mem::take(&mut self.state.lock().unwrap().changed)
    }

    #[cfg(test)]
    pub fn is_fn_hook_active(&self) -> bool {
        self.state.lock().unwrap().status == FOUND
    }

    pub fn snapshot(&self) -> (bool, bool, &'static str) {
        let status = self.state.lock().unwrap().status;
        let label = match status {
            STOPPED => "ChatGPT closed",
            CHECKING => "Checking Fn…",
            FOUND => "ChatGPT Dictate",
            ABSENT => "Fn not detected",
            _ => "Fn status unavailable",
        };
        (status != STOPPED, status == FOUND, label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_only_the_fn_helper() {
        for (command, expected) in [
            ("/Applications/ChatGPT.app/Contents/Resources/native/bare-modifier-monitor --key Fn", true),
            ("bare-modifier-monitor --mode hold --key=Fn --extra", true),
            ("bare-modifier-monitor --key Fn2", false),
            ("bare-modifier-monitor --key Shift", false),
            ("/bin/sh -c echo bare-modifier-monitor --key Fn", false),
        ] {
            use std::io::Write;
            let mut grep = Command::new("/usr/bin/grep").args(["-Eq", HELPER])
                .stdin(Stdio::piped()).spawn().unwrap();
            writeln!(grep.stdin.take().unwrap(), "{command}").unwrap();
            assert_eq!(grep.wait().unwrap().success(), expected, "{command}");
        }
    }

    #[test]
    fn inaccessible_process_list_is_not_an_idle_app() {
        assert_eq!(result(Some(0)), FOUND);
        assert_eq!(result(Some(1)), ABSENT);
        for code in [None, Some(2), Some(3)] {
            assert_eq!(result(code), UNKNOWN);
        }
        assert_eq!(interval(ABSENT, 0).as_secs(), 1);
        assert_eq!(interval(ABSENT, 100).as_secs(), 60);
        assert_eq!(interval(UNKNOWN, 0).as_secs(), 60);
    }

    #[test]
    fn stale_probe_cannot_report_a_closed_app_as_ready() {
        let (tx, rx) = mpsc::channel();
        let (resume, waiting) = mpsc::channel();
        let watcher = ChatGptWatcher::with_probe(move || {
            tx.send(()).unwrap();
            waiting.recv().unwrap();
            FOUND
        });
        watcher.set_chatgpt_running(true);
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        watcher.set_chatgpt_running(false);
        resume.send(()).unwrap();
        assert!(!watcher.is_fn_hook_active());
        assert_eq!(watcher.snapshot().2, "ChatGPT closed");
        watcher.set_chatgpt_running(true);
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(watcher.snapshot().2, "Checking Fn…");
        resume.send(()).unwrap();
        for _ in 0..300 {
            if watcher.is_fn_hook_active() {
                assert!(watcher.take_change());
                assert!(!watcher.take_change());
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("new probe never completed");
    }
}
