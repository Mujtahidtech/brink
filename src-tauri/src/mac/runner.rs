//! Runs the programs custom actions start, without letting them pile up. Each action runs one
//! at a time, has a time limit, and gets its own process group, so whatever it started ends
//! with it.

use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}
const SIGKILL: i32 = 9;
const SIGTERM: i32 = 15;

/// How long a program has to end by itself after being asked to.
const GRACE: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq, Eq)]
pub enum Failed {
    /// The same action's last run hasn't ended. Nothing was started.
    StillRunning,
    TimedOut,
    Exit(String),
    Start(String),
}

pub struct Runner {
    /// Action id to its process group (None while it is being started).
    running: Mutex<BTreeMap<u32, Option<i32>>>,
}

impl Runner {
    pub const fn new() -> Self {
        Self { running: Mutex::new(BTreeMap::new()) }
    }

    /// Runs a program for action `id` and waits for it. After `limit` it is stopped, with
    /// everything it started. Background jobs left behind by a normal end are stopped too.
    pub fn run(&self, id: u32, program: &str, args: &[String], limit: Duration) -> Result<(), Failed> {
        {
            let mut running = self.running.lock();
            if running.contains_key(&id) {
                return Err(Failed::StillRunning);
            }
            running.insert(id, None);
        }
        let result = self.run_claimed(id, program, args, limit);
        self.running.lock().remove(&id);
        result
    }

    fn run_claimed(&self, id: u32, program: &str, args: &[String], limit: Duration) -> Result<(), Failed> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| Failed::Start(e.to_string()))?;
        let group = child.id() as i32;
        self.running.lock().insert(id, Some(group));

        let deadline = Instant::now() + limit;
        let result = loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break Ok(()),
                Ok(Some(status)) => break Err(Failed::Exit(status.to_string())),
                Ok(None) if Instant::now() >= deadline => break Err(Failed::TimedOut),
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(e) => break Err(Failed::Exit(e.to_string())),
            }
        };
        end_group(&mut child, group);
        result
    }

    /// Stops everything at once. For when Haffa quits: nobody would be left to enforce limits.
    pub fn stop_all(&self) {
        for group in self.running.lock().values().flatten() {
            signal(*group, SIGKILL);
        }
    }
}

fn signal(group: i32, sig: i32) -> bool {
    // Never 0 or 1: those would mean Haffa's own group, or every process there is.
    group > 1 && unsafe { kill(-group, sig) } == 0
}

/// Asks what is left of the group to end, then makes it. The child is always reaped.
fn end_group(child: &mut Child, group: i32) {
    signal(group, SIGTERM);
    let deadline = Instant::now() + GRACE;
    loop {
        let _ = child.try_wait();
        if !signal(group, 0) {
            break;
        }
        if Instant::now() >= deadline {
            signal(group, SIGKILL);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    const LONG: Duration = Duration::from_secs(60);

    fn wait_until(what: &str, f: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !f() {
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A script that first writes its process group id to a file of its own.
    struct Script {
        pid_file: PathBuf,
        args: Vec<String>,
    }
    impl Script {
        fn new(name: &str, body: &str) -> Self {
            let pid_file = std::env::temp_dir().join(format!("haffa-runner-{name}-{}", std::process::id()));
            let _ = std::fs::remove_file(&pid_file);
            let args = vec!["-c".into(), format!("echo $$ >> '{}'; {body}", pid_file.display())];
            Self { pid_file, args }
        }
        fn run(&self, r: &Runner, id: u32, limit: Duration) -> Result<(), Failed> {
            r.run(id, "/bin/sh", &self.args, limit)
        }
        /// One group per time the script really started.
        fn groups(&self) -> Vec<i32> {
            std::fs::read_to_string(&self.pid_file).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect()
        }
        fn assert_gone(&self) {
            let g = self.groups();
            assert!(!g.is_empty(), "it never started");
            wait_until("processes left behind", || !g.iter().any(|g| signal(*g, 0)));
        }
    }
    impl Drop for Script {
        fn drop(&mut self) {
            for g in self.groups() {
                signal(g, SIGKILL);
            }
            let _ = std::fs::remove_file(&self.pid_file);
        }
    }

    #[test]
    fn a_hanging_command_and_its_children_are_stopped() {
        let r = Runner::new();
        let s = Script::new("hang", "sleep 300 & sleep 300");
        assert_eq!(s.run(&r, 1, Duration::from_secs(1)), Err(Failed::TimedOut));
        s.assert_gone();
        assert!(r.running.lock().is_empty(), "it can run again");
    }

    #[test]
    fn a_command_that_ignores_the_request_is_killed() {
        let s = Script::new("stubborn", "trap '' TERM; while :; do sleep 1; done");
        assert_eq!(s.run(&Runner::new(), 1, Duration::from_secs(1)), Err(Failed::TimedOut));
        s.assert_gone();
    }

    #[test]
    fn background_jobs_dont_outlive_their_command() {
        let s = Script::new("background", "sleep 300 & exit 0");
        assert_eq!(s.run(&Runner::new(), 1, LONG), Ok(()));
        s.assert_gone();
    }

    #[test]
    fn repeating_a_running_action_starts_nothing_and_quitting_stops_it() {
        let r = Arc::new(Runner::new());
        let s = Arc::new(Script::new("repeat", "sleep 300"));
        let first = std::thread::spawn({
            let (r, s) = (r.clone(), s.clone());
            move || s.run(&r, 1, LONG)
        });
        wait_until("it never started", || !s.groups().is_empty() && r.running.lock().get(&1).is_some_and(|g| g.is_some()));
        for _ in 0..20 {
            assert_eq!(s.run(&r, 1, LONG), Err(Failed::StillRunning));
        }
        assert_eq!(s.groups().len(), 1, "only the first one started");
        // Another action isn't held up by it.
        assert_eq!(r.run(2, "/usr/bin/true", &[], LONG), Ok(()));

        r.stop_all();
        assert!(matches!(first.join().unwrap(), Err(Failed::Exit(_))));
        s.assert_gone();
    }

    #[test]
    fn failures_are_reported_and_free_the_action() {
        let r = Runner::new();
        assert!(matches!(r.run(1, "/usr/bin/false", &[], LONG), Err(Failed::Exit(_))));
        assert!(matches!(r.run(1, "/no/such/program", &[], LONG), Err(Failed::Start(_))));
        assert_eq!(r.run(1, "/usr/bin/true", &[], LONG), Ok(()));
    }
}
