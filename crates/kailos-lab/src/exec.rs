//! Subprocesses and time behind traits, so tests can fake both.

use std::process::{Command, Output};
use std::time::SystemTime;

use crate::error::{LabError, Result};

/// Runs external programs (`qemu-img`, `ssh`, `curl`, ...).
pub trait Runner {
    /// Run `program` with `args` and wait; a non-zero exit is not an error.
    fn run(&self, program: &str, args: &[String]) -> Result<Output>;
}

/// Source of the current time.
pub trait Clock {
    /// The current time.
    fn now(&self) -> SystemTime;
}

/// [`Runner`] that spawns real processes (no shell involved).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&self, program: &str, args: &[String]) -> Result<Output> {
        Command::new(program)
            .args(args)
            .output()
            .map_err(|err| LabError::Env(format!("cannot run `{program}`: {err}")))
    }
}

/// [`Clock`] backed by the system clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// Test doubles, usable from integration tests.
pub mod testing {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{ExitStatus, Output};
    use std::time::{Duration, SystemTime};

    use super::{Clock, Runner};
    use crate::error::Result;

    /// One recorded call of a [`FakeRunner`].
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Call {
        /// Program name.
        pub program: String,
        /// Arguments.
        pub args: Vec<String>,
    }

    /// [`Runner`] that records calls and replays scripted outputs in order.
    /// With no scripted output left, a call succeeds with empty output.
    #[derive(Debug, Default)]
    pub struct FakeRunner {
        calls: RefCell<Vec<Call>>,
        script: RefCell<VecDeque<Result<Output>>>,
    }

    impl FakeRunner {
        /// An empty fake: every call succeeds with empty output.
        pub fn new() -> Self {
            Self::default()
        }

        /// Queue the next result.
        pub fn push(&self, result: Result<Output>) {
            self.script.borrow_mut().push_back(result);
        }

        /// Queue a successful output with `stdout`.
        pub fn push_stdout(&self, stdout: &str) {
            self.push(Ok(output(0, stdout, "")));
        }

        /// Queue an output with a non-zero exit `code` and `stderr`.
        pub fn push_failure(&self, code: i32, stderr: &str) {
            self.push(Ok(output(code, "", stderr)));
        }

        /// Calls recorded so far, oldest first.
        pub fn calls(&self) -> Vec<Call> {
            self.calls.borrow().clone()
        }
    }

    impl Runner for FakeRunner {
        fn run(&self, program: &str, args: &[String]) -> Result<Output> {
            self.calls.borrow_mut().push(Call {
                program: program.into(),
                args: args.to_vec(),
            });
            self.script
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| Ok(output(0, "", "")))
        }
    }

    /// Build an [`Output`] with the given exit `code`, `stdout` and `stderr`.
    pub fn output(code: i32, stdout: &str, stderr: &str) -> Output {
        Output {
            status: ExitStatus::from_raw(code << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    /// [`Clock`] fixed at a chosen instant, movable with [`FakeClock::advance`].
    #[derive(Debug)]
    pub struct FakeClock {
        now: RefCell<SystemTime>,
    }

    impl FakeClock {
        /// A clock at `secs` seconds after the Unix epoch.
        pub fn at_unix(secs: u64) -> Self {
            Self {
                now: RefCell::new(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
            }
        }

        /// Move the clock forward.
        pub fn advance(&self, by: Duration) {
            let mut now = self.now.borrow_mut();
            *now += by;
        }
    }

    impl Clock for FakeClock {
        fn now(&self) -> SystemTime {
            *self.now.borrow()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        // verifies: internal — test doubles of the runner and the clock
        #[test]
        fn fake_runner_records_and_replays() {
            let fake = FakeRunner::new();
            fake.push_stdout("hello");
            fake.push_failure(3, "boom");
            let first = fake.run("qemu-img", &["info".into()]).unwrap();
            assert_eq!(first.stdout, b"hello");
            let second = fake.run("ssh", &[]).unwrap();
            assert_eq!(second.status.code(), Some(3));
            assert!(fake.run("curl", &[]).unwrap().status.success());
            let programs: Vec<_> = fake.calls().into_iter().map(|c| c.program).collect();
            assert_eq!(programs, ["qemu-img", "ssh", "curl"]);
        }

        // verifies: internal — test doubles of the runner and the clock
        #[test]
        fn fake_clock_advances() {
            let clock = FakeClock::at_unix(100);
            clock.advance(Duration::from_secs(5));
            let secs = clock
                .now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            assert_eq!(secs, 105);
        }
    }
}
