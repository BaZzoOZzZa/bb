#![forbid(unsafe_code)]

mod model;
mod parser;
mod paths;

pub use model::*;
pub use parser::{parse_display_patch, parse_hunk_header, parse_patch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub input_bytes: usize,
    pub file_bytes: usize,
    pub line_bytes: usize,
    pub files: usize,
    pub hunks: usize,
    pub lines: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            input_bytes: 8 * 1024 * 1024,
            file_bytes: 5 * 1024 * 1024,
            line_bytes: 64 * 1024,
            files: 256,
            hunks: 65_536,
            lines: 200_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    LimitExceeded,
    InvalidUtf8,
    InvalidPath,
    InvalidHeader,
    InvalidMetadata,
    CountMismatch,
    InvalidCoordinate,
    InvalidEof,
    UnexpectedLine,
    UnsupportedPatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: ErrorKind,
    pub line: usize,
    pub byte_offset: usize,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:?} at line {} (byte {})",
            self.kind, self.line, self.byte_offset
        )
    }
}

impl std::error::Error for Diagnostic {}
