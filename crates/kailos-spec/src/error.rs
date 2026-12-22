//! Typed errors: everything that is not a finding about the repository.

use std::fmt;
use std::io;

/// A usage or I/O failure; the process exits with code 2.
#[derive(Debug)]
pub enum Error {
    /// Wrong command line.
    Usage(String),
    /// An input file (pull request event, metrics data) that cannot be used;
    /// the message names the file and the field.
    Data(String),
    /// A file system or output failure.
    Io {
        /// What was being done, usually a path.
        context: String,
        /// The underlying error.
        source: io::Error,
    },
    /// A `git` invocation failed.
    Git(String),
    /// A precondition of `new` failed (existing directory, missing template).
    Refused(String),
}

impl Error {
    /// Wrap an I/O error with the path or action it concerns.
    pub fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) | Self::Data(msg) | Self::Git(msg) | Self::Refused(msg) => {
                f.write_str(msg)
            }
            Self::Io { context, source } => write!(f, "{context}: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Result alias of the crate.
pub type Result<T> = std::result::Result<T, Error>;
