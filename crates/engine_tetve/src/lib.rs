//! `.tetve`: the engine's binary container for scenes, assets and project data.
//!
//! A file is a 32-byte header, 16-byte-aligned chunks, a table of contents (TOC) and a 32-byte
//! footer. The TOC at the end lets a reader jump straight to any chunk without scanning, and lets
//! a writer stream chunks out in one pass. Every structure is checksummed (CRC32), chunks can be
//! LZ4-compressed, and unknown optional chunks are skipped, so old readers keep working with
//! files that gained new data. See `docs/TETVE.md` for the byte-level specification.
//!
//! This crate knows nothing about what the chunks contain; chunk payload formats live in the
//! crates that own them (e.g. `engine_scene`).

#[cfg(not(target_endian = "little"))]
compile_error!("the .tetve format is little-endian; big-endian targets are not supported");

mod bytes;
mod error;
mod layout;
mod reader;
mod writer;

pub use bytes::{align_up, ByteReader, ByteWriter};
pub use error::TetveError;
pub use layout::{
    ChunkOptions, Compression, Tag, ALIGNMENT, FOOTER_LEN, HEADER_LEN, MAX_CHUNK_SIZE, TOC_ENTRY_LEN,
    VERSION_MAJOR, VERSION_MINOR,
};
pub use reader::{ChunkInfo, Container};
pub use writer::Writer;
