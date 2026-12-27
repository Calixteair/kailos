//! `kailos-lab`: a disposable VM test bench for kailOS (development tool,
//! never shipped). Synchronous code; every external program goes through
//! [`exec::Runner`] so it can be faked in tests.

pub mod cli;
pub mod config;
pub mod error;
pub mod exec;
pub mod guest;
pub mod image;
pub mod image_check;
pub mod kvm;
pub mod lab;
pub mod limits;
pub mod paths;
pub mod prune;
pub mod qemu;
pub mod qmp;
pub mod report;
pub mod scenario;
pub mod seed;
pub mod snap;
pub mod vm;
