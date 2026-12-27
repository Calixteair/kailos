//! QMP client against a fake server on a unix socket.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};

use kailos_lab::error::LabError;
use kailos_lab::qmp::Qmp;
use serde_json::{Value, json};

const GREETING: &str = r#"{"QMP":{"version":{},"capabilities":["oob"]}}"#;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("kailos-lab-qmp-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self(dir)
    }

    fn sock(&self) -> PathBuf {
        self.0.join("qmp.sock")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Serve one client: greeting, then for each request reply with the scripted
/// lines (raw JSON, one per message). Returns every request received.
fn serve(sock: &Path, replies: Vec<Vec<String>>) -> JoinHandle<Vec<Value>> {
    let listener = UnixListener::bind(sock).expect("bind");
    thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        let mut writer = stream.try_clone().expect("clone");
        let mut reader = BufReader::new(stream);
        writeln!(writer, "{GREETING}").expect("greeting");
        let mut seen = Vec::new();
        for lines in replies {
            let mut line = String::new();
            if reader.read_line(&mut line).expect("read") == 0 {
                break;
            }
            seen.push(serde_json::from_str(&line).expect("json request"));
            for l in lines {
                writeln!(writer, "{l}").expect("reply");
            }
        }
        seen
    })
}

fn ok() -> Vec<String> {
    vec![r#"{"return":{}}"#.into()]
}

// verifies: SPEC-0005/AC-5
#[test]
fn screendump_asks_qemu_for_a_png_through_qmp() {
    let dir = TempDir::new("shot");
    let server = serve(&dir.sock(), vec![ok(), ok()]);
    let mut qmp = Qmp::connect(&dir.sock()).expect("connect");
    qmp.screendump(Path::new("/out/vm/shot-1.png"))
        .expect("screendump");
    drop(qmp);
    let seen = server.join().expect("server");
    assert_eq!(seen[0], json!({"execute": "qmp_capabilities"}));
    assert_eq!(
        seen[1],
        json!({"execute": "screendump", "arguments": {"filename": "/out/vm/shot-1.png", "format": "png"}})
    );
}

// verifies: SPEC-0005/AC-6
#[test]
fn send_keys_press_a_chord_on_the_virtual_keyboard() {
    let dir = TempDir::new("keys");
    let server = serve(&dir.sock(), vec![ok(), ok(), ok(), ok()]);
    let mut qmp = Qmp::connect(&dir.sock()).expect("connect");
    qmp.send_keys(&["ctrl-alt-f2".to_string()]).expect("chord");
    qmp.type_text("A").expect("type");
    drop(qmp);
    let seen = server.join().expect("server");
    let qcodes = |v: &Value| -> Vec<String> {
        v["arguments"]["keys"]
            .as_array()
            .expect("keys")
            .iter()
            .map(|k| {
                assert_eq!(k["type"], "qcode");
                k["data"].as_str().expect("data").to_string()
            })
            .collect()
    };
    assert_eq!(seen[1]["execute"], "send-key");
    assert_eq!(qcodes(&seen[1]), ["ctrl", "alt", "f2"]);
    assert_eq!(qcodes(&seen[2]), ["shift", "a"]);
}

// verifies: internal — QMP protocol handling
#[test]
fn events_are_skipped_while_waiting_for_the_reply() {
    let dir = TempDir::new("events");
    let status = vec![
        r#"{"event":"RTC_CHANGE","data":{"offset":0},"timestamp":{"seconds":1,"microseconds":2}}"#
            .into(),
        r#"{"return":{"status":"running","running":true}}"#.into(),
    ];
    let server = serve(&dir.sock(), vec![ok(), status, ok()]);
    let mut qmp = Qmp::connect(&dir.sock()).expect("connect");
    assert_eq!(qmp.status().expect("status"), "running");
    qmp.quit().expect("quit");
    let seen = server.join().expect("server");
    assert_eq!(seen[1], json!({"execute": "query-status"}));
    assert_eq!(seen[2], json!({"execute": "quit"}));
}

// verifies: internal — error mapping of the QMP client
#[test]
fn qmp_errors_become_env_errors_with_the_description() {
    let dir = TempDir::new("error");
    let fail = vec![r#"{"error":{"class":"GenericError","desc":"no display device"}}"#.into()];
    let _server = serve(&dir.sock(), vec![ok(), fail]);
    let mut qmp = Qmp::connect(&dir.sock()).expect("connect");
    let err = qmp
        .screendump(Path::new("/out/x.png"))
        .expect_err("must fail");
    assert!(
        matches!(&err, LabError::Env(m) if m.contains("no display device")),
        "{err}"
    );
    assert_eq!(err.exit_code(), 125);
}

// verifies: internal — key validation of the QMP client
#[test]
fn unknown_keys_are_rejected_before_anything_is_sent() {
    let dir = TempDir::new("badkey");
    let server = serve(&dir.sock(), vec![ok()]);
    let mut qmp = Qmp::connect(&dir.sock()).expect("connect");
    let err = qmp.send_keys(&["nope".to_string()]).expect_err("must fail");
    assert!(matches!(err, LabError::Usage(_)));
    drop(qmp);
    assert_eq!(server.join().expect("server").len(), 1);
}
