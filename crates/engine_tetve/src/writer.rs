use crate::bytes::ByteWriter;
use crate::error::TetveError;
use crate::layout::{
    ChunkOptions, Compression, Tag, TocEntry, ALIGNMENT, END_MAGIC, HEADER_LEN, MAGIC, MAX_CHUNK_SIZE,
    MIN_COMPRESS_LEN, VERSION_MAJOR, VERSION_MINOR,
};

/// Builds a `.tetve` file in memory. Chunks appear in the order they are added, so the same
/// input always produces the same bytes.
pub struct Writer {
    body: ByteWriter,
    entries: Vec<TocEntry>,
}

impl Writer {
    pub fn new() -> Self {
        let mut body = ByteWriter::new();
        body.bytes(&[0u8; HEADER_LEN]); // header is filled in by `finish`
        Self { body, entries: Vec::new() }
    }

    pub fn add_chunk(&mut self, tag: Tag, payload: &[u8], options: ChunkOptions) -> Result<(), TetveError> {
        if self.entries.iter().any(|e| e.tag == tag) {
            return Err(TetveError::DuplicateTag(tag));
        }
        if payload.len() as u64 > MAX_CHUNK_SIZE {
            return Err(TetveError::ChunkTooLarge(tag));
        }

        let mut compression = Compression::None;
        let mut compressed = Vec::new();
        if options.compression == Compression::Lz4 && payload.len() >= MIN_COMPRESS_LEN {
            compressed = lz4_flex::block::compress(payload);
            if compressed.len() < payload.len() {
                compression = Compression::Lz4;
            }
        }
        let stored: &[u8] = if compression == Compression::Lz4 { &compressed } else { payload };

        self.body.pad_to(ALIGNMENT);
        self.entries.push(TocEntry {
            tag,
            compression,
            required: options.required,
            offset: self.body.len() as u64,
            stored_len: stored.len() as u64,
            raw_len: payload.len() as u64,
            crc32: crc32fast::hash(stored),
        });
        self.body.bytes(stored);
        Ok(())
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.body.pad_to(ALIGNMENT);
        let toc_offset = self.body.len() as u64;

        let mut toc = ByteWriter::new();
        for entry in &self.entries {
            entry.write(&mut toc);
        }
        let toc_crc = crc32fast::hash(toc.as_slice());
        self.body.bytes(toc.as_slice());

        let file_len = (self.body.len() + crate::layout::FOOTER_LEN) as u64;
        self.body.u64(toc_offset).u32(self.entries.len() as u32).u32(toc_crc).u64(file_len).bytes(&END_MAGIC);

        let mut bytes = self.body.into_vec();
        let mut header = ByteWriter::new();
        header.bytes(&MAGIC).u16(VERSION_MAJOR).u16(VERSION_MINOR).u32(0).u64(0);
        let header_crc = crc32fast::hash(header.as_slice());
        header.u32(header_crc).u32(0);
        bytes[..HEADER_LEN].copy_from_slice(header.as_slice());
        bytes
    }
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}
