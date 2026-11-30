//! Constants and fixed-size records of the container (see `docs/TETVE.md`).

use std::fmt;

use crate::bytes::{ByteReader, ByteWriter};
use crate::error::TetveError;

pub const MAGIC: [u8; 8] = [0x89, b'T', b'E', b'T', b'V', b'E', 0x0D, 0x0A];
pub const END_MAGIC: [u8; 8] = [0x0A, 0x0D, b'E', b'V', b'T', b'E', b'T', 0x89];

/// Incompatible layout changes bump the major number; readers refuse other majors.
pub const VERSION_MAJOR: u16 = 1;
/// Additive changes (new optional chunks, new reserved-field meanings) bump the minor number;
/// readers accept any minor of their major.
pub const VERSION_MINOR: u16 = 0;

pub const HEADER_LEN: usize = 32;
pub const FOOTER_LEN: usize = 32;
pub const TOC_ENTRY_LEN: usize = 40;
/// Chunk payloads start on this boundary, so typed data inside a memory-mapped or aligned buffer
/// can be read in place.
pub const ALIGNMENT: usize = 16;
/// Upper bound for a chunk's uncompressed size. Stops forged sizes from forcing huge allocations.
pub const MAX_CHUNK_SIZE: u64 = 1 << 30;
/// Payloads smaller than this are never compressed.
pub(crate) const MIN_COMPRESS_LEN: usize = 64;

pub(crate) const COMPRESSION_MASK: u32 = 0xF;
pub(crate) const FLAG_REQUIRED: u32 = 1 << 4;

/// Four-character chunk identifier.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tag(pub [u8; 4]);

impl Tag {
    pub const fn new(tag: &[u8; 4]) -> Self {
        Self(*tag)
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.iter().all(|b| b.is_ascii_graphic()) {
            f.write_str(std::str::from_utf8(&self.0).unwrap_or("????"))
        } else {
            write!(f, "{:02X}{:02X}{:02X}{:02X}", self.0[0], self.0[1], self.0[2], self.0[3])
        }
    }
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tag({self})")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
    None,
    Lz4,
    /// A code this reader does not know; the chunk cannot be read.
    Unknown(u8),
}

impl Compression {
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Lz4 => 1,
            Self::Unknown(c) => c,
        }
    }

    pub(crate) fn from_code(code: u8) -> Self {
        match code {
            0 => Self::None,
            1 => Self::Lz4,
            c => Self::Unknown(c),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChunkOptions {
    /// `Lz4` is a request: the writer keeps the compressed form only if it is smaller.
    pub compression: Compression,
    /// Readers that do not understand a required chunk must refuse the file.
    pub required: bool,
}

impl Default for ChunkOptions {
    fn default() -> Self {
        Self { compression: Compression::None, required: false }
    }
}

impl ChunkOptions {
    pub fn required() -> Self {
        Self { required: true, ..Self::default() }
    }

    pub fn compressed(mut self) -> Self {
        self.compression = Compression::Lz4;
        self
    }
}

/// On-disk TOC record (40 bytes).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TocEntry {
    pub tag: Tag,
    pub compression: Compression,
    pub required: bool,
    pub offset: u64,
    pub stored_len: u64,
    pub raw_len: u64,
    pub crc32: u32,
}

impl TocEntry {
    pub fn write(&self, w: &mut ByteWriter) {
        let flags = u32::from(self.compression.code()) | if self.required { FLAG_REQUIRED } else { 0 };
        w.bytes(&self.tag.0)
            .u32(flags)
            .u64(self.offset)
            .u64(self.stored_len)
            .u64(self.raw_len)
            .u32(self.crc32)
            .u32(0); // reserved
    }

    pub fn read(r: &mut ByteReader<'_>) -> Result<Self, TetveError> {
        let mut tag = [0u8; 4];
        tag.copy_from_slice(r.bytes(4)?);
        let flags = r.u32()?;
        let entry = Self {
            tag: Tag(tag),
            compression: Compression::from_code((flags & COMPRESSION_MASK) as u8),
            required: flags & FLAG_REQUIRED != 0,
            offset: r.u64()?,
            stored_len: r.u64()?,
            raw_len: r.u64()?,
            crc32: r.u32()?,
        };
        let _reserved = r.u32()?;
        Ok(entry)
    }
}
