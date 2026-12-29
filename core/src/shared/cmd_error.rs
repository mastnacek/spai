//! How a command fails: wrong use (exit code 2) or a failure (exit code 1).

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CmdError {
    Usage(String),
    Failed(String),
}

impl CmdError {
    pub fn code(&self) -> u8 {
        match self {
            CmdError::Usage(_) => 2,
            CmdError::Failed(_) => 1,
        }
    }
}

impl fmt::Display for CmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (CmdError::Usage(m) | CmdError::Failed(m)) = self;
        f.write_str(m)
    }
}

impl From<String> for CmdError {
    fn from(m: String) -> Self {
        CmdError::Failed(m)
    }
}
