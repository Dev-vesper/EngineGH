# The `.tetve` format

Binary container for scenes, assets and project data. Design goals: fast load (no parsing of
bulk data), random access to chunks, integrity checking, forward compatibility, deterministic
output, safe reading of untrusted files.

All integers are **little-endian** (the crate refuses to compile on big-endian targets).

## Container (`engine_tetve`)

```
offset 0      Header           32 bytes
offset 32     Chunk payloads   each starts on a 16-byte boundary, zero padding between
toc_offset    TOC              chunk_count x 40 bytes (16-byte aligned)
file_len-32   Footer           32 bytes
```

### Header (32 bytes)

| off | size | field |
|----:|-----:|-------|
| 0 | 8 | magic `89 'T' 'E' 'T' 'V' 'E' 0D 0A` (PNG-style: detects 8-bit stripping and newline conversion) |
| 8 | 2 | version major (readers refuse a different major) |
| 10 | 2 | version minor (readers accept any minor of their major) |
| 12 | 4 | flags, reserved (0) |
| 16 | 8 | reserved (0) |
| 24 | 4 | CRC32 of bytes 0..24 |
| 28 | 4 | reserved (0) |

### TOC entry (40 bytes)

| off | size | field |
|----:|-----:|-------|
| 0 | 4 | tag (four ASCII chars) |
| 4 | 4 | flags: bits 0-3 compression (0 none, 1 LZ4 block), bit 4 **required** |
| 8 | 8 | absolute offset of the stored bytes (multiple of 16, >= 32) |
| 16 | 8 | stored length |
| 24 | 8 | raw (uncompressed) length, <= 1 GiB |
| 32 | 4 | CRC32 of the stored bytes |
| 36 | 4 | reserved (0) |

### Footer (32 bytes)

| off | size | field |
|----:|-----:|-------|
| 0 | 8 | TOC offset |
| 8 | 4 | TOC entry count |
| 12 | 4 | CRC32 of the TOC bytes |
| 16 | 8 | total file length (detects truncation and appended data) |
| 24 | 8 | end magic `0A 0D 'E' 'V' 'T' 'E' 'T' 89` |

### Rules

* **Reading** starts at the footer, validates the TOC, then reads only the chunks it needs. A
  chunk's CRC is checked when that chunk is read, so one damaged chunk does not block others.
* **Compatibility:** a chunk marked *required* that the reader does not know makes the file
  unreadable; unknown *optional* chunks are ignored. New data therefore goes into new optional
  chunks (minor version bump); layout changes of existing chunks bump the major version.
* **Compression:** LZ4 block format per chunk. The writer keeps it only if it is smaller; payloads
  under 64 bytes are never compressed. Uncompressed chunks are read in place without copying.
* **Determinism:** chunks are written in insertion order; equal input gives equal bytes.
* **Safety:** every offset and length is checked against the file before use; counts read from
  the file never size an allocation; raw sizes above 1 GiB are rejected before decompression.

## Scene chunks (`engine_scene`)

A scene file contains these chunks. Their payload layout has its own version
(`SCENE_LAYOUT_VERSION`, currently 1), separate from the container version.

| tag | required | content |
|-----|:--------:|---------|
| `META` | no | UTF-8 writer identification |
| `CDIC` | yes | component dictionary |
| `ECST` | yes | entity tables (LZ4) |
| `ENVR` | no | environment |

**`CDIC`:** `u32 layout, u32 count`, then per component `u32 name_len, name bytes (UTF-8),
u32 record_size, u32 component_layout_version`. Only components that occur in the file are
listed. The name is the stable identity of a component.

**`ECST`:** `u32 layout, u32 table_count`, then per table
`u32 entity_count, u16 column_count, u16 0`, then per column
`u16 dictionary_index, u8 kind (1 = fixed-size records), u8 0, u32 record_size, u64 offset`
(offset from the start of the payload). Header area is padded to 16 bytes; column data follows,
each column 16-byte aligned, `record_size * entity_count` bytes of back-to-back records.

Entities are grouped by the exact set of persisted components they have (like ECS archetypes),
so each column is contiguous and loading is one bulk operation per table.

**`ENVR`:** `u32 layout`, then a 28-byte record (`light_dir f32[3], sky f32[3], fog_density f32`).

### Component records

A persisted component defines a `repr(C)` *record* with explicit field widths (see the `Persist`
trait). The record, not the in-memory struct, is what is written. A file whose record size or
layout version differs from the build's registration is refused instead of misread.

* Names of components that the loader does not know are skipped and reported.
* Derived state (e.g. `PreviousTransform`) is not stored; it is rebuilt during the bulk load.

## Extending

* New kind of data (assets, project settings): new optional chunk with its own tag and layout
  version, owned by the crate that understands it.
* New column kind (variable-length data): reserve a new `kind` value; old readers reject tables
  with unknown kinds, so mark such files with a bumped scene layout version.
* Stable entity ids / hierarchy: planned as an additional chunk plus a scene layout bump.
