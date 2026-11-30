use std::borrow::Cow;

use engine_tetve::{
    ChunkOptions, Compression, Container, Tag, TetveError, Writer, ALIGNMENT, FOOTER_LEN, HEADER_LEN,
    TOC_ENTRY_LEN,
};

const AAAA: Tag = Tag::new(b"AAAA");
const BBBB: Tag = Tag::new(b"BBBB");
const CCCC: Tag = Tag::new(b"CCCC");

/// Highly compressible and an incompressible pseudo-random payload.
fn repetitive(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 7) as u8).collect()
}

fn noise(n: usize) -> Vec<u8> {
    let mut x: u32 = 0x1234_5678;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 8) as u8
        })
        .collect()
}

fn sample_file() -> Vec<u8> {
    let mut w = Writer::new();
    w.add_chunk(AAAA, &repetitive(4000), ChunkOptions::default().compressed()).unwrap();
    w.add_chunk(BBBB, b"hello tetve", ChunkOptions::required()).unwrap();
    w.finish()
}

fn toc_offset(bytes: &[u8]) -> usize {
    u64::from_le_bytes(bytes[bytes.len() - FOOTER_LEN..][..8].try_into().unwrap()) as usize
}

/// Recomputes the TOC checksum after a test edited TOC bytes.
fn fix_toc_crc(bytes: &mut [u8]) {
    let start = toc_offset(bytes);
    let count = u32::from_le_bytes(bytes[bytes.len() - FOOTER_LEN + 8..][..4].try_into().unwrap()) as usize;
    let crc = crc32fast::hash(&bytes[start..start + count * TOC_ENTRY_LEN]);
    let at = bytes.len() - FOOTER_LEN + 12;
    bytes[at..at + 4].copy_from_slice(&crc.to_le_bytes());
}

fn fix_header_crc(bytes: &mut [u8]) {
    let crc = crc32fast::hash(&bytes[..24]);
    bytes[24..28].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn chunks_round_trip_raw_and_compressed() {
    let bytes = sample_file();
    let c = Container::parse(&bytes).unwrap();
    assert_eq!(c.chunks().len(), 2);
    assert_eq!(&*c.read(AAAA).unwrap().unwrap(), repetitive(4000).as_slice());
    assert_eq!(&*c.read(BBBB).unwrap().unwrap(), b"hello tetve");
    assert!(c.read(CCCC).unwrap().is_none());
    c.verify_all().unwrap();
}

#[test]
fn raw_chunks_are_read_in_place_and_compressed_ones_are_decoded() {
    let bytes = sample_file();
    let c = Container::parse(&bytes).unwrap();
    assert!(matches!(c.read(BBBB).unwrap().unwrap(), Cow::Borrowed(_)), "no copy for stored chunks");
    assert!(matches!(c.read(AAAA).unwrap().unwrap(), Cow::Owned(_)));
}

#[test]
fn compression_is_kept_only_when_it_helps() {
    let mut w = Writer::new();
    w.add_chunk(AAAA, &repetitive(4000), ChunkOptions::default().compressed()).unwrap();
    w.add_chunk(BBBB, &noise(4000), ChunkOptions::default().compressed()).unwrap();
    w.add_chunk(CCCC, b"tiny", ChunkOptions::default().compressed()).unwrap();
    let bytes = w.finish();
    let c = Container::parse(&bytes).unwrap();

    let a = c.find(AAAA).unwrap();
    assert_eq!(a.compression, Compression::Lz4);
    assert!(a.stored_len < a.raw_len / 4, "repetitive data should shrink a lot");
    assert_eq!(c.find(BBBB).unwrap().compression, Compression::None, "incompressible stays raw");
    assert_eq!(c.find(CCCC).unwrap().compression, Compression::None, "tiny payloads stay raw");
    c.verify_all().unwrap();
}

#[test]
fn chunk_payloads_start_on_16_byte_boundaries() {
    let mut w = Writer::new();
    for (i, len) in [1usize, 17, 100, 3, 64].into_iter().enumerate() {
        let tag = Tag([b'T', b'0' + i as u8, 0, 0]);
        w.add_chunk(tag, &noise(len), ChunkOptions::default()).unwrap();
    }
    let bytes = w.finish();
    let c = Container::parse(&bytes).unwrap();
    assert_eq!(c.chunks().len(), 5);
    for info in c.chunks() {
        assert_eq!(info.offset % ALIGNMENT as u64, 0, "{}", info.tag);
    }
}

#[test]
fn output_is_deterministic_and_chunk_order_is_insertion_order() {
    assert_eq!(sample_file(), sample_file());
    let bytes = sample_file();
    let tags: Vec<Tag> = Container::parse(&bytes).unwrap().chunks().iter().map(|c| c.tag).collect();
    assert_eq!(tags, vec![AAAA, BBBB]);
}

#[test]
fn empty_container_is_valid() {
    let bytes = Writer::new().finish();
    assert_eq!(bytes.len(), HEADER_LEN + FOOTER_LEN);
    assert!(Container::parse(&bytes).unwrap().chunks().is_empty());
}

#[test]
fn duplicate_tags_are_rejected_by_the_writer() {
    let mut w = Writer::new();
    w.add_chunk(AAAA, b"x", ChunkOptions::default()).unwrap();
    assert_eq!(w.add_chunk(AAAA, b"y", ChunkOptions::default()), Err(TetveError::DuplicateTag(AAAA)));
}

#[test]
fn a_damaged_chunk_fails_alone_and_others_stay_readable() {
    let mut bytes = sample_file();
    let b = *Container::parse(&bytes).unwrap().find(BBBB).unwrap();
    bytes[b.offset as usize] ^= 0xFF;

    let c = Container::parse(&bytes).expect("structure is intact");
    assert_eq!(c.read(BBBB), Err(TetveError::ChunkChecksum(BBBB)));
    assert!(c.read(AAAA).unwrap().is_some(), "chunk checks are lazy and independent");
    assert_eq!(c.verify_all(), Err(TetveError::ChunkChecksum(BBBB)));
}

#[test]
fn header_damage_is_detected() {
    let good = sample_file();

    let mut bad_magic = good.clone();
    bad_magic[1] = b'X';
    assert_eq!(Container::parse(&bad_magic).err(), Some(TetveError::BadMagic));

    let mut bad_version_bytes = good.clone();
    bad_version_bytes[8] ^= 0x01; // changes major without fixing the checksum
    assert_eq!(Container::parse(&bad_version_bytes).err(), Some(TetveError::HeaderChecksum));

    assert!(matches!(Container::parse(&[]), Err(TetveError::Truncated { .. })));
    assert!(matches!(Container::parse(b"not a tetve file at all, just some text"), Err(_)));
}

#[test]
fn toc_and_footer_damage_is_detected() {
    let good = sample_file();

    let mut bad_toc = good.clone();
    bad_toc[toc_offset(&good) + 9] ^= 0x01;
    assert_eq!(Container::parse(&bad_toc).err(), Some(TetveError::TocChecksum));

    let mut garbage_appended = good.clone();
    garbage_appended.extend_from_slice(b"junk");
    assert!(matches!(Container::parse(&garbage_appended), Err(TetveError::Corrupt(_))));

    let mut bad_end = good.clone();
    let last = bad_end.len() - 1;
    bad_end[last] ^= 0x01;
    assert!(matches!(Container::parse(&bad_end), Err(TetveError::Corrupt(_))));
}

#[test]
fn every_truncation_is_an_error_and_never_a_panic() {
    let good = sample_file();
    for len in 0..good.len() {
        assert!(Container::parse(&good[..len]).is_err(), "prefix of {len} bytes must not parse");
    }
}

#[test]
fn newer_minor_versions_load_but_newer_majors_do_not() {
    let mut minor = sample_file();
    minor[10..12].copy_from_slice(&7u16.to_le_bytes());
    fix_header_crc(&mut minor);
    assert_eq!(Container::parse(&minor).unwrap().version().1, 7);

    let mut major = sample_file();
    major[8..10].copy_from_slice(&2u16.to_le_bytes());
    fix_header_crc(&mut major);
    assert_eq!(Container::parse(&major).err(), Some(TetveError::UnsupportedVersion { major: 2, minor: 0 }));
}

#[test]
fn unknown_optional_chunks_are_ignored_but_unknown_required_ones_are_refused() {
    let bytes = sample_file(); // AAAA optional, BBBB required
    let c = Container::parse(&bytes).unwrap();
    assert_eq!(c.check_required(&[BBBB]), Ok(()), "unknown optional AAAA is fine");
    assert_eq!(c.check_required(&[AAAA]), Err(TetveError::UnknownRequiredChunk(BBBB)));
}

#[test]
fn forged_sizes_cannot_force_huge_allocations() {
    let mut bytes = sample_file();
    // raw_len of the first TOC entry sits at entry offset 24.
    let at = toc_offset(&bytes) + 24;
    bytes[at..at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    fix_toc_crc(&mut bytes);
    assert_eq!(Container::parse(&bytes).err(), Some(TetveError::ChunkTooLarge(AAAA)));
}

#[test]
fn forged_chunk_ranges_are_rejected() {
    let mut bytes = sample_file();
    let at = toc_offset(&bytes) + 8; // offset field of entry 0
    let beyond = (bytes.len() as u64 * 2).to_le_bytes();
    bytes[at..at + 8].copy_from_slice(&beyond);
    fix_toc_crc(&mut bytes);
    assert!(matches!(Container::parse(&bytes), Err(TetveError::Corrupt(_))));

    let mut misaligned = sample_file();
    let at = toc_offset(&misaligned) + 8;
    let off = u64::from_le_bytes(misaligned[at..at + 8].try_into().unwrap()) + 1;
    misaligned[at..at + 8].copy_from_slice(&off.to_le_bytes());
    fix_toc_crc(&mut misaligned);
    assert!(matches!(Container::parse(&misaligned), Err(TetveError::Corrupt(_))));
}

#[test]
fn random_corruption_never_panics() {
    let good = sample_file();
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for _ in 0..3000 {
        let mut bytes = good.clone();
        for _ in 0..1 + next() % 4 {
            let i = (next() as usize) % bytes.len();
            bytes[i] ^= 1 << (next() % 8);
        }
        // Any outcome except a panic is acceptable.
        if let Ok(c) = Container::parse(&bytes) {
            let _ = c.verify_all();
        }
    }
}
