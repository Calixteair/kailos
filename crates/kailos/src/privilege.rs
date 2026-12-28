//! Identity of the running process.

/// Returns true when the effective user id is 0.
///
/// The one place that asks; every root rule (C-27) goes through it.
pub fn is_root() -> bool {
    rustix::process::geteuid().is_root()
}
