use std::borrow::Cow;

use crate::bytes::ByteReader;
use crate::error::TetveError;
use crate::layout::{
    Compression, Tag, TocEntry, ALIGNMENT, END_MAGIC, FOOTER_LEN, HEADER_LEN, MAGIC, MAX_CHUNK_SIZE, TOC_ENTRY_LEN,
    VERSION_MAJOR,
};

/// One TOC record, for tools and for deciding which chunks to load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkInfo {
    pub tag: Tag,
    pub compression: Compression,
    pub required: bool,
    /// Absolute file offset of the stored bytes.
    pub offset: u64,
    pub stored_len: u64,
    pub raw_len: u64,
    pub crc32: u32,
}

impl From<TocEntry> for ChunkInfo {
    fn from(e: TocEntry) -> Self {
        Self {
            tag: e.tag,
            compression: e.compression,
            required: e.required,
            offset: e.offset,
            stored_len: e.stored_len,
            raw_len: e.raw_len,
            crc32: e.crc32,
        }
    }
}

/// A parsed `.tetve` file borrowing its bytes. Parsing validates the header, footer and TOC and
/// the placement of every chunk; a chunk's own checksum is verified when the chunk is read, so
/// loading one chunk never pays for the others.
pub struct Container<'a> {
    bytes: &'a [u8],
    version: (u16, u16),
    chunks: Vec<ChunkInfo>,
}

impl<'a> Container<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TetveError> {
        if bytes.len() < HEADER_LEN + FOOTER_LEN {
            return Err(TetveError::Truncated { context: "file" });
        }

        // Header.
        let mut h = ByteReader::new(&bytes[..HEADER_LEN], "header");
        if h.bytes(8)? != MAGIC {
            return Err(TetveError::BadMagic);
        }
        let (major, minor) = (h.u16()?, h.u16()?);
        let _flags = h.u32()?;
        let _reserved = h.u64()?;
        if h.u32()? != crc32fast::hash(&bytes[..24]) {
            return Err(TetveError::HeaderChecksum);
        }
        if major != VERSION_MAJOR {
            return Err(TetveError::UnsupportedVersion { major, minor });
        }

        // Footer.
        let footer_start = bytes.len() - FOOTER_LEN;
        let mut f = ByteReader::new(&bytes[footer_start..], "footer");
        let toc_offset = f.u64()?;
        let toc_count = f.u32()? as usize;
        let toc_crc = f.u32()?;
        let file_len = f.u64()?;
        if f.bytes(8)? != END_MAGIC {
            return Err(TetveError::Corrupt("end marker missing"));
        }
        if file_len != bytes.len() as u64 {
            return Err(TetveError::Corrupt("file length does not match footer"));
        }

        // TOC.
        let toc_len = toc_count.checked_mul(TOC_ENTRY_LEN).ok_or(TetveError::Corrupt("TOC size overflow"))?;
        let toc_start = usize::try_from(toc_offset).map_err(|_| TetveError::Corrupt("TOC offset"))?;
        let toc_end = toc_start.checked_add(toc_len).filter(|&e| e <= footer_start && toc_start >= HEADER_LEN);
        let toc_end = toc_end.ok_or(TetveError::Corrupt("TOC lies outside the file"))?;
        let toc_bytes = &bytes[toc_start..toc_end];
        if crc32fast::hash(toc_bytes) != toc_crc {
            return Err(TetveError::TocChecksum);
        }

        let mut r = ByteReader::new(toc_bytes, "table of contents");
        let mut chunks: Vec<ChunkInfo> = Vec::new(); // no pre-allocation from an untrusted count
        for _ in 0..toc_count {
            let entry = TocEntry::read(&mut r)?;
            if chunks.iter().any(|c| c.tag == entry.tag) {
                return Err(TetveError::DuplicateTag(entry.tag));
            }
            let end = entry.offset.checked_add(entry.stored_len);
            let in_data_region = entry.offset >= HEADER_LEN as u64 && end.is_some_and(|e| e <= toc_offset);
            if !in_data_region || entry.offset % ALIGNMENT as u64 != 0 {
                return Err(TetveError::Corrupt("chunk lies outside the data region"));
            }
            if entry.raw_len > MAX_CHUNK_SIZE {
                return Err(TetveError::ChunkTooLarge(entry.tag));
            }
            chunks.push(entry.into());
        }
        Ok(Self { bytes, version: (major, minor), chunks })
    }

    pub fn version(&self) -> (u16, u16) {
        self.version
    }

    pub fn chunks(&self) -> &[ChunkInfo] {
        &self.chunks
    }

    pub fn find(&self, tag: Tag) -> Option<&ChunkInfo> {
        self.chunks.iter().find(|c| c.tag == tag)
    }

    /// Fails if the file contains a *required* chunk that is not in `known`. Optional unknown
    /// chunks are fine: that is how newer files stay readable by older tools.
    pub fn check_required(&self, known: &[Tag]) -> Result<(), TetveError> {
        match self.chunks.iter().find(|c| c.required && !known.contains(&c.tag)) {
            Some(c) => Err(TetveError::UnknownRequiredChunk(c.tag)),
            None => Ok(()),
        }
    }

    /// The uncompressed payload of `tag`, or `None` if absent. Verifies the chunk's checksum.
    /// Uncompressed chunks are returned as a borrowed slice of the file (no copy).
    pub fn read(&self, tag: Tag) -> Result<Option<Cow<'a, [u8]>>, TetveError> {
        self.find(tag).map(|info| self.read_chunk(info)).transpose()
    }

    pub fn read_chunk(&self, info: &ChunkInfo) -> Result<Cow<'a, [u8]>, TetveError> {
        // Range was validated in `parse`, so these conversions cannot fail on a parsed file.
        let start = info.offset as usize;
        let stored = &self.bytes[start..start + info.stored_len as usize];
        if crc32fast::hash(stored) != info.crc32 {
            return Err(TetveError::ChunkChecksum(info.tag));
        }
        match info.compression {
            Compression::None => {
                if info.stored_len != info.raw_len {
                    return Err(TetveError::Corrupt("stored and raw size differ for an uncompressed chunk"));
                }
                Ok(Cow::Borrowed(stored))
            }
            Compression::Lz4 => {
                let raw = lz4_flex::block::decompress(stored, info.raw_len as usize)
                    .map_err(|e| TetveError::Decompress { tag: info.tag, message: e.to_string() })?;
                if raw.len() as u64 != info.raw_len {
                    return Err(TetveError::Corrupt("decompressed size differs from the TOC"));
                }
                Ok(Cow::Owned(raw))
            }
            Compression::Unknown(code) => Err(TetveError::UnknownCompression { tag: info.tag, code }),
        }
    }

    /// Reads every chunk, verifying all checksums.
    pub fn verify_all(&self) -> Result<(), TetveError> {
        self.chunks.iter().try_for_each(|c| self.read_chunk(c).map(|_| ()))
    }
}
