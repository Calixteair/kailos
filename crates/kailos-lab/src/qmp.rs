//! Minimal QMP client over a unix socket: screenshots, keys, status, quit.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::error::{LabError, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_millis(100);
const IO_TIMEOUT: Duration = Duration::from_secs(30);

/// A connection to a QEMU monitor socket.
#[derive(Debug)]
pub struct Qmp {
    reader: BufReader<UnixStream>,
}

fn env_err(what: &str, err: impl std::fmt::Display) -> LabError {
    LabError::Env(format!("QMP: {what}: {err}"))
}

impl Qmp {
    /// Connect to a QMP socket (retrying for a few seconds while QEMU creates
    /// it), read the greeting and negotiate capabilities.
    pub fn connect(socket: &Path) -> Result<Self> {
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let stream = loop {
            match UnixStream::connect(socket) {
                Ok(s) => break s,
                Err(err) if Instant::now() >= deadline => {
                    return Err(LabError::Env(format!(
                        "QMP: cannot connect to {} ({err}); is the VM running?",
                        socket.display()
                    )));
                }
                Err(_) => sleep(RETRY_DELAY),
            }
        };
        for set in [UnixStream::set_read_timeout, UnixStream::set_write_timeout] {
            set(&stream, Some(IO_TIMEOUT)).map_err(|e| env_err("cannot set timeout", e))?;
        }
        let mut qmp = Self {
            reader: BufReader::new(stream),
        };
        let greeting = qmp.read_message()?;
        if greeting.get("QMP").is_none() {
            return Err(LabError::Env(format!(
                "QMP: unexpected greeting: {greeting}"
            )));
        }
        qmp.execute("qmp_capabilities", None)?;
        Ok(qmp)
    }

    /// Save a screenshot as PNG (written by QEMU itself, no network involved).
    pub fn screendump(&mut self, dest: &Path) -> Result<()> {
        let filename = dest.to_str().ok_or_else(|| {
            LabError::Usage(format!(
                "screenshot path is not valid UTF-8: {}",
                dest.display()
            ))
        })?;
        self.execute(
            "screendump",
            Some(json!({ "filename": filename, "format": "png" })),
        )
        .map(drop)
    }

    /// Press one chord: all keys down together, then released. Each item is a
    /// key name or several joined with `-` (`ctrl-alt-f2`, `shift-a`, `ret`).
    pub fn send_keys(&mut self, keys: &[String]) -> Result<()> {
        let qcodes = parse_chord(keys)?;
        self.send_chord(&qcodes)
    }

    /// Type a plain string on a US keyboard layout, one chord per character.
    pub fn type_text(&mut self, text: &str) -> Result<()> {
        for ch in text.chars() {
            let chord = char_chord(ch)?;
            self.send_chord(&chord)?;
        }
        Ok(())
    }

    /// Ask QEMU to quit.
    pub fn quit(&mut self) -> Result<()> {
        self.execute("quit", None).map(drop)
    }

    /// Run state of the VM (`running`, `paused`, ...).
    pub fn status(&mut self) -> Result<String> {
        let value = self.execute("query-status", None)?;
        value
            .get("status")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| LabError::Env(format!("QMP: unexpected query-status reply: {value}")))
    }

    fn send_chord(&mut self, qcodes: &[String]) -> Result<()> {
        let keys: Vec<Value> = qcodes
            .iter()
            .map(|q| json!({ "type": "qcode", "data": q }))
            .collect();
        self.execute("send-key", Some(json!({ "keys": keys })))
            .map(drop)
    }

    fn execute(&mut self, command: &str, arguments: Option<Value>) -> Result<Value> {
        let mut request = json!({ "execute": command });
        if let (Some(args), Some(map)) = (arguments, request.as_object_mut()) {
            map.insert("arguments".into(), args);
        }
        let stream = self.reader.get_mut();
        writeln!(stream, "{request}")
            .and_then(|()| stream.flush())
            .map_err(|e| env_err(&format!("cannot send `{command}`"), e))?;
        loop {
            let msg = self.read_message()?;
            if msg.get("event").is_some() {
                continue;
            }
            if let Some(err) = msg.get("error") {
                let desc = err
                    .get("desc")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error");
                return Err(LabError::Env(format!("QMP `{command}` failed: {desc}")));
            }
            if let Some(ret) = msg.get("return") {
                return Ok(ret.clone());
            }
        }
    }

    fn read_message(&mut self) -> Result<Value> {
        let mut line = String::new();
        let n = self
            .reader
            .read_line(&mut line)
            .map_err(|e| env_err("cannot read from QEMU (did it exit?)", e))?;
        if n == 0 {
            return Err(LabError::Env("QMP: QEMU closed the connection".into()));
        }
        serde_json::from_str(&line).map_err(|e| env_err("invalid JSON from QEMU", e))
    }
}

/// Resolve the key names of a chord to QMP qcodes.
fn parse_chord(keys: &[String]) -> Result<Vec<String>> {
    let qcodes = keys
        .iter()
        .flat_map(|k| k.split('-'))
        .map(qcode)
        .collect::<Result<Vec<_>>>()?;
    if qcodes.is_empty() {
        return Err(LabError::Usage("no key to send".into()));
    }
    Ok(qcodes)
}

/// The qcode of one key name (case-insensitive).
fn qcode(name: &str) -> Result<String> {
    let lower = name.to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "enter" | "return" | "ret" => "ret",
        "esc" | "escape" => "esc",
        "space" | "spc" => "spc",
        "backspace" | "bs" => "backspace",
        "control" | "ctrl" => "ctrl",
        "super" | "win" | "meta" => "meta_l",
        "del" | "delete" => "delete",
        "pageup" | "pgup" => "pgup",
        "pagedown" | "pgdn" => "pgdn",
        "ins" | "insert" => "insert",
        "plus" => "kp_add",
        other if is_plain_qcode(other) => other,
        _ => return Err(LabError::Usage(format!("unknown key name `{name}`"))),
    };
    Ok(mapped.to_string())
}

fn is_plain_qcode(name: &str) -> bool {
    const NAMED: &[&str] = &[
        "shift",
        "alt",
        "tab",
        "up",
        "down",
        "left",
        "right",
        "home",
        "end",
        "minus",
        "equal",
        "comma",
        "dot",
        "slash",
        "backslash",
        "semicolon",
        "apostrophe",
        "grave_accent",
        "bracket_left",
        "bracket_right",
        "caps_lock",
        "print",
        "sysrq",
        "menu",
    ];
    let single = name.len() == 1
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let function = name
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n));
    single || function || NAMED.contains(&name)
}

/// The chord that types one character on a US layout.
fn char_chord(ch: char) -> Result<Vec<String>> {
    let shifted = |q: &str| vec!["shift".to_string(), q.to_string()];
    let plain = |q: &str| vec![q.to_string()];
    let chord = match ch {
        'a'..='z' | '0'..='9' => plain(&ch.to_string()),
        'A'..='Z' => shifted(&ch.to_ascii_lowercase().to_string()),
        ' ' => plain("spc"),
        '\n' => plain("ret"),
        '\t' => plain("tab"),
        '-' => plain("minus"),
        '=' => plain("equal"),
        ',' => plain("comma"),
        '.' => plain("dot"),
        '/' => plain("slash"),
        '\\' => plain("backslash"),
        ';' => plain("semicolon"),
        '\'' => plain("apostrophe"),
        '`' => plain("grave_accent"),
        '[' => plain("bracket_left"),
        ']' => plain("bracket_right"),
        '_' => shifted("minus"),
        '+' => shifted("equal"),
        ':' => shifted("semicolon"),
        '"' => shifted("apostrophe"),
        '<' => shifted("comma"),
        '>' => shifted("dot"),
        '?' => shifted("slash"),
        '|' => shifted("backslash"),
        '~' => shifted("grave_accent"),
        '{' => shifted("bracket_left"),
        '}' => shifted("bracket_right"),
        '!' => shifted("1"),
        '@' => shifted("2"),
        '#' => shifted("3"),
        '$' => shifted("4"),
        '%' => shifted("5"),
        '^' => shifted("6"),
        '&' => shifted("7"),
        '*' => shifted("8"),
        '(' => shifted("9"),
        ')' => shifted("0"),
        other => {
            return Err(LabError::Usage(format!("cannot type character {other:?}")));
        }
    };
    Ok(chord)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    // verifies: internal — key and character mapping
    #[test]
    fn chords_resolve_to_qcodes() {
        assert_eq!(
            parse_chord(&names(&["ctrl-alt-f2"])).unwrap(),
            ["ctrl", "alt", "f2"]
        );
        assert_eq!(parse_chord(&names(&["shift-a"])).unwrap(), ["shift", "a"]);
        assert_eq!(parse_chord(&names(&["Enter"])).unwrap(), ["ret"]);
        assert_eq!(
            parse_chord(&names(&["ctrl", "alt", "f2"])).unwrap(),
            ["ctrl", "alt", "f2"]
        );
        assert_eq!(parse_chord(&names(&["spc"])).unwrap(), ["spc"]);
    }

    // verifies: internal — key and character mapping
    #[test]
    fn unknown_or_empty_keys_are_usage_errors() {
        assert!(matches!(
            parse_chord(&names(&["bogus"])),
            Err(LabError::Usage(_))
        ));
        assert!(matches!(
            parse_chord(&names(&["f13"])),
            Err(LabError::Usage(_))
        ));
        assert!(matches!(parse_chord(&[]), Err(LabError::Usage(_))));
    }

    // verifies: internal — key and character mapping
    #[test]
    fn characters_map_to_us_layout() {
        assert_eq!(char_chord('a').unwrap(), ["a"]);
        assert_eq!(char_chord('A').unwrap(), ["shift", "a"]);
        assert_eq!(char_chord('_').unwrap(), ["shift", "minus"]);
        assert_eq!(char_chord('\n').unwrap(), ["ret"]);
        assert!(char_chord('é').is_err());
    }
}
