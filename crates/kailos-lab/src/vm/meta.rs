//! Per-VM metadata (`meta.json`) and SSH port allocation.

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::VmSpec;
use crate::error::{LabError, Result};

/// Content of `meta.json`: what is needed to start the VM again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    /// VM name.
    pub name: String,
    /// Memory in MiB.
    pub memory_mb: u32,
    /// Number of CPUs.
    pub cpus: u32,
    /// Host port (127.0.0.1) forwarded to the guest SSH port.
    pub ssh_port: u16,
    /// Ready image backing the disk overlay.
    pub ready_image: PathBuf,
}

impl Meta {
    /// The QEMU parameters of this VM.
    pub fn spec(&self) -> VmSpec {
        VmSpec {
            name: self.name.clone(),
            memory_mb: self.memory_mb,
            cpus: self.cpus,
        }
    }

    /// Read a `meta.json`.
    pub fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|err| LabError::Env(format!("cannot read {}: {err}", path.display())))?;
        serde_json::from_str(&text)
            .map_err(|err| LabError::Env(format!("invalid {}: {err}", path.display())))
    }

    /// Write a `meta.json`.
    pub fn write(&self, path: &Path) -> Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| LabError::Env(format!("cannot encode metadata: {err}")))?;
        std::fs::write(path, text)
            .map_err(|err| LabError::Env(format!("cannot write {}: {err}", path.display())))
    }
}

/// Ask the OS for a free port on the loopback interface.
pub fn free_port() -> Result<u16> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|addr| addr.port())
        .map_err(|err| LabError::Env(format!("no free SSH port on 127.0.0.1: {err}")))
}

/// Whether `port` can be bound on the loopback interface right now.
pub fn port_is_free(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}
