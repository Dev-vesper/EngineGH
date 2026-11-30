use std::fmt;

use crate::layout::Tag;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TetveError {
    /// Fewer bytes than the structure being read needs.
    Truncated { context: &'static str },
    BadMagic,
    HeaderChecksum,
    UnsupportedVersion { major: u16, minor: u16 },
    /// Footer, TOC or chunk placement is inconsistent with the file.
    Corrupt(&'static str),
    TocChecksum,
    ChunkChecksum(Tag),
    UnknownCompression { tag: Tag, code: u8 },
    Decompress { tag: Tag, message: String },
    ChunkTooLarge(Tag),
    DuplicateTag(Tag),
    /// A chunk marked required is not understood by this reader.
    UnknownRequiredChunk(Tag),
    InvalidUtf8 { context: &'static str },
}

impl fmt::Display for TetveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { context } => write!(f, "file truncated while reading {context}"),
            Self::BadMagic => write!(f, "not a .tetve file (bad magic)"),
            Self::HeaderChecksum => write!(f, "header checksum mismatch"),
            Self::UnsupportedVersion { major, minor } => {
                write!(f, "unsupported container version {major}.{minor}")
            }
            Self::Corrupt(what) => write!(f, "corrupt file: {what}"),
            Self::TocChecksum => write!(f, "table of contents checksum mismatch"),
            Self::ChunkChecksum(tag) => write!(f, "chunk `{tag}` checksum mismatch"),
            Self::UnknownCompression { tag, code } => write!(f, "chunk `{tag}` uses unknown compression {code}"),
            Self::Decompress { tag, message } => write!(f, "chunk `{tag}` failed to decompress: {message}"),
            Self::ChunkTooLarge(tag) => write!(f, "chunk `{tag}` exceeds the size limit"),
            Self::DuplicateTag(tag) => write!(f, "chunk `{tag}` added twice"),
            Self::UnknownRequiredChunk(tag) => write!(f, "file requires unknown chunk `{tag}`"),
            Self::InvalidUtf8 { context } => write!(f, "invalid UTF-8 in {context}"),
        }
    }
}

impl std::error::Error for TetveError {}
