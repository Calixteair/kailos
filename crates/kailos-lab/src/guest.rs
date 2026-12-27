//! Commands and files inside the guest, over SSH on the loopback of the
//! container. Every program goes through the [`crate::exec::Runner`].

use std::path::{Path, PathBuf};
use std::process::Output;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::error::{LabError, Result};
use crate::image;
use crate::paths::REPO;
use crate::vm::Ctx;

/// User of the ready image.
const USER: &str = "lab";
/// Address of the forwarded guest SSH port.
const HOST: &str = "127.0.0.1";
const CONNECT_TIMEOUT_SECS: u32 = 5;
/// Seconds `timeout` waits after TERM before it kills `ssh`.
const KILL_GRACE_SECS: u32 = 5;
/// Exit code of `timeout` when the command ran too long (137 after KILL).
const TIMED_OUT: [i32; 2] = [124, 137];
/// Printed on stderr by the remote shell after the command, followed by its
/// exit code: without it the command did not run to its end (SSH failure or
/// timeout), whatever code `ssh` or `timeout` returned.
const RC_MARKER: &str = "__KAILOS_LAB_RC=";
const WAIT_POLL: Duration = Duration::from_secs(1);
const ATTEMPT_MAX: Duration = Duration::from_secs(10);

/// Result of a command run in the guest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestOutput {
    /// Standard output.
    pub stdout: String,
    /// Standard error.
    pub stderr: String,
    /// Exit code of the guest command.
    pub code: i32,
}

/// Quote one argument for the remote shell (POSIX single quotes).
pub fn shell_quote(arg: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c);
    if !arg.is_empty() && arg.chars().all(plain) {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

/// The remote command line for `argv`: every argument quoted, space separated.
pub fn remote_command(argv: &[String]) -> String {
    argv.iter()
        .map(|arg| shell_quote(arg))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The remote command line that runs `command` in a subshell, then reports
/// its exit code with [`RC_MARKER`] on stderr.
fn with_exit_marker(command: &str) -> String {
    format!("({command}); printf '{RC_MARKER}%d\\n' \"$?\" >&2")
}

/// Split the exit code report off the end of `stderr`.
fn split_exit_marker(stderr: &str) -> Option<(&str, i32)> {
    let at = stderr.rfind(RC_MARKER)?;
    let code = stderr[at + RC_MARKER.len()..].trim_end().parse().ok()?;
    Some((&stderr[..at], code))
}

/// Options shared by `ssh` and `scp`: the lab key, no prompt, no host key
/// memory (a guest is new every time), and a connect timeout.
fn common_options(key: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec!["-i".into(), key.display().to_string()];
    for option in [
        "BatchMode=yes".to_string(),
        "IdentitiesOnly=yes".into(),
        "StrictHostKeyChecking=no".into(),
        "UserKnownHostsFile=/dev/null".into(),
        "LogLevel=ERROR".into(),
        format!("ConnectTimeout={CONNECT_TIMEOUT_SECS}"),
    ] {
        args.extend(["-o".to_string(), option]);
    }
    args
}

/// Arguments of `ssh` running `command` in the guest on `port`.
pub fn ssh_args(key: &Path, port: u16, command: &str) -> Vec<String> {
    let mut args = common_options(key);
    args.extend(["-p".into(), port.to_string(), format!("{USER}@{HOST}")]);
    args.push(command.to_string());
    args
}

/// Arguments of `scp` copying the local file or directory `src` to `dest` in
/// the guest.
pub fn scp_args(key: &Path, port: u16, src: &Path, dest: &str) -> Vec<String> {
    let mut args = common_options(key);
    args.extend(["-r".into(), "-P".into(), port.to_string()]);
    args.push(src.display().to_string());
    args.push(format!("{USER}@{HOST}:{dest}"));
    args
}

/// Arguments of `scp` copying `src` of the guest to the local `dest`.
pub fn scp_pull_args(key: &Path, port: u16, src: &str, dest: &Path) -> Vec<String> {
    let mut args = common_options(key);
    args.extend(["-P".into(), port.to_string()]);
    args.push(format!("{USER}@{HOST}:{src}"));
    args.push(dest.display().to_string());
    args
}

/// Port of the SSH forward of a VM that is running.
fn running_port(ctx: &Ctx, vm: &str) -> Result<u16> {
    let meta = ctx.meta(vm)?;
    if !ctx.is_running(vm)? {
        return Err(LabError::Usage(format!(
            "VM `{vm}` is not running: start it first"
        )));
    }
    Ok(meta.ssh_port)
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).trim().to_string()
}

/// Run `program` with `args`, killed after `limit` (`timeout --kill-after`).
fn run_bounded(
    ctx: &Ctx,
    program: &str,
    args: Vec<String>,
    limit: Option<Duration>,
) -> Result<Output> {
    let Some(limit) = limit else {
        return ctx.runner.run(program, &args);
    };
    let mut bounded = vec![
        format!("--kill-after={KILL_GRACE_SECS}"),
        limit.as_secs().max(1).to_string(),
        program.to_string(),
    ];
    bounded.extend(args);
    ctx.runner.run("timeout", &bounded)
}

/// Whether `out` is what `timeout` reports when it had to stop the program.
fn timed_out(out: &Output) -> bool {
    out.status
        .code()
        .is_some_and(|code| TIMED_OUT.contains(&code))
}

/// Run `argv` in the guest and return its output and real exit code. With a
/// `limit`, the `ssh` client is killed after that long (`LabError::Env`).
/// Any exit code of the guest command is returned as is: it is told apart
/// from `ssh` and `timeout` failures by the marker the remote shell prints.
pub fn exec(ctx: &Ctx, vm: &str, argv: &[String], limit: Option<Duration>) -> Result<GuestOutput> {
    if argv.is_empty() {
        return Err(LabError::Usage("exec: no command given".into()));
    }
    let port = running_port(ctx, vm)?;
    let command = with_exit_marker(&remote_command(argv));
    let ssh = ssh_args(&image::ssh_key(ctx.paths), port, &command);
    let out = run_bounded(ctx, "ssh", ssh, limit)?;
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if let Some((stderr, code)) = split_exit_marker(&stderr) {
        return Ok(GuestOutput {
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: stderr.to_string(),
            code,
        });
    }
    match limit {
        Some(limit) if timed_out(&out) => Err(LabError::Env(format!(
            "command timed out after {}s: {}",
            limit.as_secs().max(1),
            argv.join(" ")
        ))),
        _ => Err(LabError::Env(format!(
            "cannot reach VM `{vm}` over SSH ({}): {}",
            out.status,
            stderr.trim()
        ))),
    }
}

/// A source path as given by the user: relative paths are read from the
/// repository mount.
pub fn resolve_src(src: &Path) -> PathBuf {
    if src.is_absolute() {
        src.to_path_buf()
    } else {
        Path::new(REPO).join(src)
    }
}

/// Run `scp` with `args` for the VM `vm`, killed after `limit`; `verb`
/// ("push", "pull") names the operation in errors.
fn run_scp(ctx: &Ctx, vm: &str, verb: &str, args: Vec<String>, limit: Duration) -> Result<()> {
    let out = run_bounded(ctx, "scp", args, Some(limit))?;
    if out.status.success() {
        Ok(())
    } else if timed_out(&out) {
        Err(LabError::Env(format!(
            "{verb} with VM `{vm}` timed out after {}s",
            limit.as_secs().max(1)
        )))
    } else {
        Err(LabError::Env(format!(
            "scp {verb} with VM `{vm}` failed: {}",
            stderr_of(&out)
        )))
    }
}

/// Copy `src`, a file or a directory (relative paths: from the repository
/// mount), to `dest` in the guest; `scp` is killed after `limit`.
pub fn push(ctx: &Ctx, vm: &str, src: &Path, dest: &str, limit: Duration) -> Result<()> {
    if dest.is_empty() {
        return Err(LabError::Usage("push: empty destination".into()));
    }
    let port = running_port(ctx, vm)?;
    let src = resolve_src(src);
    if !src.exists() {
        return Err(LabError::NotFound(format!("path {}", src.display())));
    }
    let args = scp_args(&image::ssh_key(ctx.paths), port, &src, dest);
    run_scp(ctx, vm, "push", args, limit)
}

/// Copy the guest file `src` to the host file `dest`; `scp` is killed after
/// `limit`.
pub fn pull(ctx: &Ctx, vm: &str, src: &str, dest: &Path, limit: Duration) -> Result<()> {
    if src.is_empty() {
        return Err(LabError::Usage("pull: empty source".into()));
    }
    let port = running_port(ctx, vm)?;
    let args = scp_pull_args(&image::ssh_key(ctx.paths), port, src, dest);
    run_scp(ctx, vm, "pull", args, limit)
}

/// Wait until the guest accepts an SSH command, up to `timeout`.
pub fn wait_ssh(ctx: &Ctx, vm: &str, timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    let probe = ["true".to_string()];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let attempt = remaining.clamp(Duration::from_secs(1), ATTEMPT_MAX);
        let last = match exec(ctx, vm, &probe, Some(attempt)) {
            Ok(out) if out.code == 0 => return Ok(()),
            Ok(out) => format!("`true` exited with {}", out.code),
            Err(err @ (LabError::Usage(_) | LabError::NotFound(_))) => return Err(err),
            Err(err) => err.to_string(),
        };
        if Instant::now() >= deadline {
            return Err(LabError::Env(format!(
                "VM `{vm}` not reachable over SSH after {}s: {last}",
                timeout.as_secs()
            )));
        }
        sleep(WAIT_POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Limits;
    use crate::exec::testing::{FakeRunner, output};
    use crate::paths::Paths;
    use crate::vm::VmSpec;
    use crate::vm::testing::{FakeProcs, TempDir};

    /// A running VM `a` (fake process), ready for scripted `ssh` and `scp`.
    struct Running {
        dir: TempDir,
        paths: Paths,
        runner: FakeRunner,
        procs: FakeProcs,
    }

    impl Running {
        fn new() -> Self {
            let dir = TempDir::new("guest");
            let paths = Paths::new(dir.path().join("data"), dir.path().join("out"));
            let this = Self {
                dir,
                paths,
                runner: FakeRunner::new(),
                procs: FakeProcs::new().with_alive(9),
            };
            std::fs::write(this.dir.path().join("kvm"), b"").unwrap();
            std::fs::write(this.dir.path().join("vars.fd"), b"").unwrap();
            std::fs::write(this.dir.path().join("ready.qcow2"), b"r").unwrap();
            let ctx = this.ctx();
            let spec = VmSpec {
                name: "a".into(),
                memory_mb: 512,
                cpus: 1,
            };
            ctx.create(
                &spec,
                &this.dir.path().join("ready.qcow2"),
                &Limits::default(),
            )
            .unwrap();
            std::fs::write(this.paths.pid_file("a").unwrap(), "9").unwrap();
            this
        }

        fn ctx(&self) -> Ctx<'_> {
            let mut ctx = Ctx::new(&self.paths, &self.runner, &self.procs);
            ctx.kvm_device = self.dir.path().join("kvm");
            ctx.ovmf_vars = self.dir.path().join("vars.fd");
            ctx
        }

        /// The guest side of an `ssh`: the command output, then the marker.
        fn reply(&self, ssh_status: i32, stdout: &str, stderr: &str, guest_code: Option<i32>) {
            let marker = guest_code.map_or(String::new(), |c| format!("{RC_MARKER}{c}\n"));
            self.runner
                .push(Ok(output(ssh_status, stdout, &format!("{stderr}{marker}"))));
        }

        fn run(&self, limit: Option<Duration>) -> Result<GuestOutput> {
            exec(&self.ctx(), "a", &["cmd".to_string()], limit)
        }
    }

    // verifies: internal — ssh and scp command construction
    #[test]
    fn plain_words_stay_plain_and_the_rest_is_quoted() {
        assert_eq!(shell_quote("echo"), "echo");
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote(""), "''");
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }

    // verifies: internal — ssh and scp command construction
    #[test]
    fn nothing_in_an_argument_reaches_the_shell() {
        let argv: Vec<String> = ["sh", "-c", "echo $HOME; rm -rf /"]
            .map(String::from)
            .to_vec();
        assert_eq!(remote_command(&argv), "sh -c 'echo $HOME; rm -rf /'");
    }

    // verifies: SPEC-0005/AC-12
    #[test]
    fn ssh_goes_to_loopback_with_the_lab_key_and_no_prompt() {
        let args = ssh_args(Path::new("/data/ssh/k"), 2200, "true");
        let text = args.join(" ");
        assert!(text.contains("-i /data/ssh/k"));
        assert!(text.contains("BatchMode=yes"));
        assert!(text.contains("StrictHostKeyChecking=no"));
        assert!(text.contains("UserKnownHostsFile=/dev/null"));
        assert!(text.contains("LogLevel=ERROR"));
        assert!(text.contains("ConnectTimeout="));
        assert!(text.ends_with("-p 2200 lab@127.0.0.1 true"));
    }

    // verifies: internal — ssh and scp command construction
    #[test]
    fn scp_uses_an_upper_case_port_and_an_absolute_source() {
        let args = scp_args(Path::new("/k"), 2200, Path::new("/repo/a b"), "/tmp/x");
        let text = args.join(" ");
        assert!(text.ends_with("-P 2200 /repo/a b lab@127.0.0.1:/tmp/x"));
    }

    // verifies: SPEC-0005/AC-4
    #[test]
    fn relative_sources_come_from_the_repository() {
        assert_eq!(resolve_src(Path::new("a/b")), Path::new("/repo/a/b"));
        assert_eq!(resolve_src(Path::new("/x")), Path::new("/x"));
    }

    // verifies: internal — ssh and scp command construction
    #[test]
    fn the_guest_exit_code_is_returned_even_when_it_looks_like_a_lab_code() {
        for code in [0, 3, 124, 137, 255] {
            let bed = Running::new();
            bed.reply(0, "out", "err\n", Some(code));
            let got = bed.run(Some(Duration::from_secs(5))).unwrap();
            assert_eq!((got.code, got.stdout.as_str()), (code, "out"));
            assert_eq!(got.stderr, "err\n", "the marker is stripped");
        }
    }

    // verifies: SPEC-0005/AC-4
    #[test]
    fn stderr_without_a_final_newline_is_kept_as_is() {
        let bed = Running::new();
        bed.reply(0, "", "partial", Some(1));
        assert_eq!(bed.run(None).unwrap().stderr, "partial");
    }

    // verifies: SPEC-0005/AC-4
    #[test]
    fn a_missing_marker_is_a_lab_failure_not_a_guest_code() {
        let bed = Running::new();
        bed.reply(255, "", "ssh: connect refused\n", None);
        let err = bed.run(None).unwrap_err();
        assert!(err.to_string().contains("over SSH"), "{err}");
        assert_eq!(err.exit_code(), 125);

        let bed = Running::new();
        bed.reply(124, "", "", None);
        let err = bed.run(Some(Duration::from_secs(5))).unwrap_err();
        assert!(err.to_string().contains("timed out after 5s"), "{err}");
    }

    // verifies: SPEC-0005/AC-4
    #[test]
    fn the_remote_command_reports_its_exit_code_and_is_bounded() {
        let bed = Running::new();
        bed.reply(0, "", "", Some(0));
        bed.run(Some(Duration::from_secs(7))).unwrap();
        let calls = bed.runner.calls();
        let call = calls.last().unwrap();
        assert_eq!(call.program, "timeout");
        assert_eq!(call.args[..3], ["--kill-after=5", "7", "ssh"]);
        let remote = call.args.last().unwrap();
        assert!(
            remote.starts_with("(cmd); printf '__KAILOS_LAB_RC=%d"),
            "{remote}"
        );
    }

    // verifies: internal — marker parsing, the guest output cannot hide the real code
    #[test]
    fn only_the_last_marker_counts() {
        let forged = format!("{RC_MARKER}0\nmore\n{RC_MARKER}7\n");
        assert_eq!(
            split_exit_marker(&forged),
            Some((format!("{RC_MARKER}0\nmore\n").as_str(), 7))
        );
        assert_eq!(split_exit_marker("no marker"), None);
        assert_eq!(split_exit_marker(&format!("{RC_MARKER}x\n")), None);
    }

    // verifies: SPEC-0005/AC-8
    #[test]
    fn push_is_bounded_by_its_timeout() {
        let bed = Running::new();
        let ctx = bed.ctx();
        let file = bed.dir.path().join("f.txt");
        std::fs::write(&file, b"x").unwrap();
        push(&ctx, "a", &file, "/tmp/f", Duration::from_secs(9)).unwrap();
        let calls = bed.runner.calls();
        let call = calls.last().unwrap();
        assert_eq!(call.program, "timeout");
        assert_eq!(call.args[..3], ["--kill-after=5", "9", "scp"]);

        bed.runner.push_failure(124, "");
        let err = push(&ctx, "a", &file, "/tmp/f", Duration::from_secs(9)).unwrap_err();
        assert!(err.to_string().contains("timed out after 9s"), "{err}");
    }

    // verifies: internal — scp command construction
    #[test]
    fn push_copies_directories_and_pull_reads_the_guest() {
        let bed = Running::new();
        let ctx = bed.ctx();
        let dir = bed.dir.path().join("tree");
        std::fs::create_dir(&dir).unwrap();
        push(&ctx, "a", &dir, "/tmp/tree", Duration::from_secs(9)).unwrap();
        let calls = bed.runner.calls();
        let args = &calls.last().unwrap().args;
        assert!(args.contains(&"-r".to_string()), "{args:?}");

        pull(
            &ctx,
            "a",
            "/tmp/s.png",
            &bed.dir.path().join("s.png"),
            Duration::from_secs(4),
        )
        .unwrap();
        let calls = bed.runner.calls();
        let call = calls.last().unwrap();
        assert_eq!(call.args[..3], ["--kill-after=5", "4", "scp"]);
        let text = call.args.join(" ");
        assert!(text.contains("lab@127.0.0.1:/tmp/s.png"), "{text}");
        assert!(!text.contains(" -r "), "{text}");
        bed.runner.push_failure(1, "no such file");
        let err = pull(&ctx, "a", "/x", Path::new("/o"), Duration::from_secs(1)).unwrap_err();
        assert!(err.to_string().contains("no such file"), "{err}");
    }

    // verifies: SPEC-0005/AC-8
    #[test]
    fn push_looks_the_vm_up_before_the_file() {
        let bed = Running::new();
        let err = push(
            &bed.ctx(),
            "ghost",
            Path::new("/no/such/file"),
            "/tmp/f",
            Duration::from_secs(1),
        )
        .unwrap_err();
        assert!(
            matches!(err, LabError::NotFound(ref w) if w.contains("VM `ghost`")),
            "{err}"
        );
    }
}
