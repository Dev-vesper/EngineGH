//! Scene files on top of the `.tetve` container.
//!
//! Chunks (see `docs/TETVE.md`):
//!
//! * `META` (optional) writer identification string.
//! * `CDIC` (required) component dictionary: name, record size and layout version of every
//!   component used in the file.
//! * `ECST` (required) entity tables. Entities are grouped by the exact set of components they
//!   have, like ECS archetypes; each table stores one contiguous column of fixed-size records
//!   per component. Loading maps a column straight into the ECS with one bulk operation.
//! * `ENVR` (optional) environment record.
//!
//! Loading is atomic (a fresh `World` is built and handed back; a failure leaves the caller's
//! world untouched), validates every offset and size before using it, and never allocates from an
//! untrusted count.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::mem::size_of;
use std::path::Path;

use engine_render::Environment;
use engine_tetve::{
    align_up, ByteReader, ByteWriter, ChunkInfo, ChunkOptions, Container, Tag, TetveError, Writer, ALIGNMENT,
};
use hecs::{ColumnBatchType, Entity, World};

use crate::persist::EnvironmentRecord;
use crate::registry::{Entry, SceneRegistry};

pub const FILE_EXTENSION: &str = "tetve";
pub const TAG_META: Tag = Tag::new(b"META");
pub const TAG_CDIC: Tag = Tag::new(b"CDIC");
pub const TAG_ECST: Tag = Tag::new(b"ECST");
pub const TAG_ENVR: Tag = Tag::new(b"ENVR");
const KNOWN_TAGS: [Tag; 4] = [TAG_META, TAG_CDIC, TAG_ECST, TAG_ENVR];

/// Layout version of the scene chunks above (independent of the container version).
pub const SCENE_LAYOUT_VERSION: u32 = 1;
const COLUMN_KIND_POD: u8 = 1;
/// Sanity bound per table; keeps forged counts from requesting absurd allocations.
const MAX_TABLE_ENTITIES: u32 = 1 << 26;

#[derive(Debug)]
pub enum SceneError {
    Io(String),
    Container(TetveError),
    Malformed(&'static str),
    UnsupportedLayout { found: u32, supported: u32 },
    MissingChunk(Tag),
    /// A component's record layout in the file differs from the one in this build.
    LayoutMismatch { name: String, file_stride: u32, file_layout: u32, expected_stride: u32, expected_layout: u32 },
}

impl From<TetveError> for SceneError {
    fn from(e: TetveError) -> Self {
        Self::Container(e)
    }
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) => write!(f, "I/O error: {m}"),
            Self::Container(e) => write!(f, "{e}"),
            Self::Malformed(m) => write!(f, "malformed scene data: {m}"),
            Self::UnsupportedLayout { found, supported } => {
                write!(f, "scene layout version {found} is newer than supported version {supported}")
            }
            Self::MissingChunk(tag) => write!(f, "scene file lacks required chunk `{tag}`"),
            Self::LayoutMismatch { name, file_stride, file_layout, expected_stride, expected_layout } => write!(
                f,
                "component `{name}`: file has layout v{file_layout} ({file_stride} bytes), this build expects \\
                 v{expected_layout} ({expected_stride} bytes); a migration is needed"
            ),
        }
    }
}

impl std::error::Error for SceneError {}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct LoadReport {
    pub entities: usize,
    /// Component names in the file that the registry does not know (their columns are skipped).
    pub unknown_components: Vec<String>,
}

pub struct LoadedScene {
    pub world: World,
    /// `None` if the file carries no environment.
    pub environment: Option<Environment>,
    pub report: LoadReport,
}

// ------------------------------------------------------------------------------------------
// Parsed (validated) representation, shared by the loader and the inspector.
// ------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentInfo {
    pub name: String,
    pub stride: u32,
    pub layout_version: u32,
}

struct Column {
    dict_index: usize,
    /// Byte range inside the ECST payload.
    start: usize,
    end: usize,
}

struct Table {
    entities: u32,
    columns: Vec<Column>,
}

struct Parsed<'a> {
    components: Vec<ComponentInfo>,
    tables: Vec<Table>,
    ecst: Cow<'a, [u8]>,
    environment: Option<EnvironmentRecord>,
}

fn layout_check(found: u32) -> Result<(), SceneError> {
    if found == SCENE_LAYOUT_VERSION {
        Ok(())
    } else if found > SCENE_LAYOUT_VERSION {
        Err(SceneError::UnsupportedLayout { found, supported: SCENE_LAYOUT_VERSION })
    } else {
        Err(SceneError::Malformed("unknown older scene layout (no migration available)"))
    }
}

fn parse<'a>(container: &Container<'a>) -> Result<Parsed<'a>, SceneError> {
    container.check_required(&KNOWN_TAGS)?;

    // Component dictionary.
    let cdic = container.read(TAG_CDIC)?.ok_or(SceneError::MissingChunk(TAG_CDIC))?;
    let mut r = ByteReader::new(&cdic, "component dictionary");
    layout_check(r.u32()?)?;
    let count = r.u32()?;
    let mut components: Vec<ComponentInfo> = Vec::new(); // grown per entry, never pre-sized from the file
    for _ in 0..count {
        let name_len = r.u32()? as usize;
        let name = r.str(name_len)?.to_owned();
        components.push(ComponentInfo { name, stride: r.u32()?, layout_version: r.u32()? });
    }

    // Entity tables.
    let ecst = container.read(TAG_ECST)?.ok_or(SceneError::MissingChunk(TAG_ECST))?;
    let mut r = ByteReader::new(&ecst, "entity tables");
    layout_check(r.u32()?)?;
    let table_count = r.u32()?;
    let mut tables: Vec<Table> = Vec::new();
    for _ in 0..table_count {
        let entities = r.u32()?;
        let column_count = r.u16()?;
        let _reserved = r.u16()?;
        if entities > MAX_TABLE_ENTITIES {
            return Err(SceneError::Malformed("table has too many entities"));
        }
        if column_count == 0 {
            return Err(SceneError::Malformed("table without columns"));
        }
        let mut columns = Vec::new();
        for _ in 0..column_count {
            let dict_index = usize::from(r.u16()?);
            let kind = r.u8()?;
            let _reserved = r.u8()?;
            let stride = r.u32()? as usize;
            let offset = usize::try_from(r.u64()?).map_err(|_| SceneError::Malformed("column offset"))?;

            if kind != COLUMN_KIND_POD {
                return Err(SceneError::Malformed("unsupported column kind"));
            }
            let component = components.get(dict_index).ok_or(SceneError::Malformed("column names no component"))?;
            if stride == 0 || stride != component.stride as usize {
                return Err(SceneError::Malformed("column stride disagrees with the dictionary"));
            }
            let end = stride
                .checked_mul(entities as usize)
                .and_then(|len| offset.checked_add(len))
                .filter(|&end| end <= ecst.len())
                .ok_or(SceneError::Malformed("column lies outside the chunk"))?;
            columns.push(Column { dict_index, start: offset, end });
        }
        tables.push(Table { entities, columns });
    }

    // Environment.
    let environment = match container.read(TAG_ENVR)? {
        None => None,
        Some(bytes) => {
            let mut r = ByteReader::new(&bytes, "environment");
            layout_check(r.u32()?)?;
            let record = r.bytes(size_of::<EnvironmentRecord>())?;
            Some(bytemuck::pod_read_unaligned(record))
        }
    };

    Ok(Parsed { components, tables, ecst, environment })
}

// ------------------------------------------------------------------------------------------
// Saving
// ------------------------------------------------------------------------------------------

struct TablePlan {
    entities: Vec<Entity>,
    /// Indices into `registry.entries`, ascending.
    components: Vec<u16>,
}

pub fn save_to_bytes(world: &World, environment: &Environment, registry: &SceneRegistry) -> Result<Vec<u8>, SceneError> {
    // Group entities by their exact set of registered components. BTreeMap keeps the table order
    // deterministic, so equal worlds produce equal files.
    let mut groups: BTreeMap<Vec<u16>, Vec<Entity>> = BTreeMap::new();
    for entity_ref in world.iter() {
        let entity = entity_ref.entity();
        let set: Vec<u16> = registry
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| (e.has)(world, entity))
            .map(|(i, _)| i as u16)
            .collect();
        if !set.is_empty() {
            groups.entry(set).or_default().push(entity);
        }
    }
    let plans: Vec<TablePlan> =
        groups.into_iter().map(|(components, entities)| TablePlan { entities, components }).collect();

    // Dictionary: the registered components that actually occur, in registry order.
    let used: BTreeSet<u16> = plans.iter().flat_map(|p| p.components.iter().copied()).collect();
    let dict_index: BTreeMap<u16, u16> = used.iter().enumerate().map(|(pos, &ri)| (ri, pos as u16)).collect();

    let mut cdic = ByteWriter::new();
    cdic.u32(SCENE_LAYOUT_VERSION).u32(used.len() as u32);
    for &ri in &used {
        let entry = &registry.entries[usize::from(ri)];
        cdic.u32(entry.name.len() as u32).bytes(entry.name.as_bytes()).u32(entry.stride as u32).u32(entry.layout_version);
    }

    // Entity tables: headers first (sizes are known up front), then 16-byte-aligned column data.
    let header_len = align_up(
        8 + plans.iter().map(|p| 8 + 16 * p.components.len()).sum::<usize>(),
        ALIGNMENT,
    );
    let mut head = ByteWriter::new();
    head.u32(SCENE_LAYOUT_VERSION).u32(plans.len() as u32);
    let mut data: Vec<u8> = Vec::new();
    for plan in &plans {
        let entity_count = u32::try_from(plan.entities.len()).map_err(|_| SceneError::Malformed("too many entities"))?;
        head.u32(entity_count).u16(plan.components.len() as u16).u16(0);
        for &ri in &plan.components {
            let entry = &registry.entries[usize::from(ri)];
            data.resize(align_up(data.len(), ALIGNMENT), 0);
            let offset = header_len + data.len();
            (entry.gather)(world, &plan.entities, &mut data);
            head.u16(dict_index[&ri]).u8(COLUMN_KIND_POD).u8(0).u32(entry.stride as u32).u64(offset as u64);
        }
    }
    head.pad_to(ALIGNMENT);
    debug_assert_eq!(head.len(), header_len);
    let mut ecst = head.into_vec();
    ecst.extend_from_slice(&data);

    let mut envr = ByteWriter::new();
    envr.u32(SCENE_LAYOUT_VERSION).bytes(bytemuck::bytes_of(&EnvironmentRecord::from(environment)));

    let mut writer = Writer::new();
    let meta = concat!("engine_scene ", env!("CARGO_PKG_VERSION"));
    writer.add_chunk(TAG_META, meta.as_bytes(), ChunkOptions::default())?;
    writer.add_chunk(TAG_CDIC, cdic.as_slice(), ChunkOptions::required())?;
    writer.add_chunk(TAG_ECST, &ecst, ChunkOptions::required().compressed())?;
    writer.add_chunk(TAG_ENVR, envr.as_slice(), ChunkOptions::default())?;
    Ok(writer.finish())
}

/// Writes the scene (creating parent directories). The file is written next to the target and
/// renamed into place, so a crash mid-write never destroys the previous save.
pub fn save_to_file(
    path: &Path,
    world: &World,
    environment: &Environment,
    registry: &SceneRegistry,
) -> Result<usize, SceneError> {
    let bytes = save_to_bytes(world, environment, registry)?;
    let entities = Container::parse(&bytes).ok().and_then(|c| count_entities(&c).ok()).unwrap_or(0);

    let io = |e: std::io::Error| SceneError::Io(format!("{}: {e}", path.display()));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    std::fs::write(&temp, &bytes).map_err(io)?;
    std::fs::rename(&temp, path).map_err(io)?;
    Ok(entities)
}

fn count_entities(container: &Container<'_>) -> Result<usize, SceneError> {
    Ok(parse(container)?.tables.iter().map(|t| t.entities as usize).sum())
}

// ------------------------------------------------------------------------------------------
// Loading
// ------------------------------------------------------------------------------------------

pub fn load_from_bytes(bytes: &[u8], registry: &SceneRegistry) -> Result<LoadedScene, SceneError> {
    let container = Container::parse(bytes)?;
    let parsed = parse(&container)?;

    // Match dictionary entries to registered components and check that the layouts agree.
    let mut unknown = BTreeSet::new();
    let mut matched: Vec<Option<&Entry>> = Vec::new();
    for component in &parsed.components {
        match registry.find(&component.name) {
            Some(entry) => {
                if entry.stride != component.stride as usize || entry.layout_version != component.layout_version {
                    return Err(SceneError::LayoutMismatch {
                        name: component.name.clone(),
                        file_stride: component.stride,
                        file_layout: component.layout_version,
                        expected_stride: entry.stride as u32,
                        expected_layout: entry.layout_version,
                    });
                }
                matched.push(Some(entry));
            }
            None => {
                unknown.insert(component.name.clone());
                matched.push(None);
            }
        }
    }

    let mut world = World::new();
    let mut entities = 0;
    for table in &parsed.tables {
        let known: Vec<(&Entry, &[u8])> = table
            .columns
            .iter()
            .filter_map(|c| matched[c.dict_index].map(|entry| (entry, &parsed.ecst[c.start..c.end])))
            .collect();
        if known.is_empty() || table.entities == 0 {
            continue;
        }

        let mut ty = ColumnBatchType::new();
        for (entry, _) in &known {
            (entry.add_type)(&mut ty);
            if let Some(derived) = &entry.derived {
                (derived.add_type)(&mut ty);
            }
        }
        let mut builder = ty.into_batch(table.entities);
        for (entry, column) in &known {
            (entry.fill)(&mut builder, column).map_err(|_| SceneError::Malformed("column does not match its component"))?;
            if let Some(derived) = &entry.derived {
                (derived.fill)(&mut builder, column).map_err(|_| SceneError::Malformed("derived column conflict"))?;
            }
        }
        let batch = builder.build().map_err(|_| SceneError::Malformed("incomplete column batch"))?;
        entities += world.spawn_column_batch(batch).count();
    }

    Ok(LoadedScene {
        world,
        environment: parsed.environment.map(Environment::from),
        report: LoadReport { entities, unknown_components: unknown.into_iter().collect() },
    })
}

pub fn load_from_file(path: &Path, registry: &SceneRegistry) -> Result<LoadedScene, SceneError> {
    let bytes = std::fs::read(path).map_err(|e| SceneError::Io(format!("{}: {e}", path.display())))?;
    load_from_bytes(&bytes, registry)
}

// ------------------------------------------------------------------------------------------
// Inspection (used by the `tetve` tool)
// ------------------------------------------------------------------------------------------

#[derive(Debug)]
pub struct TableSummary {
    pub entities: u32,
    pub components: Vec<String>,
}

#[derive(Debug)]
pub struct SceneSummary {
    pub container_version: (u16, u16),
    pub chunks: Vec<ChunkInfo>,
    pub components: Vec<ComponentInfo>,
    pub tables: Vec<TableSummary>,
    pub has_environment: bool,
}

impl SceneSummary {
    pub fn entity_count(&self) -> usize {
        self.tables.iter().map(|t| t.entities as usize).sum()
    }
}

/// Validates every chunk (checksums, structure, offsets) and describes the file without needing
/// a component registry.
pub fn inspect(bytes: &[u8]) -> Result<SceneSummary, SceneError> {
    let container = Container::parse(bytes)?;
    container.verify_all()?;
    let parsed = parse(&container)?;
    let tables = parsed
        .tables
        .iter()
        .map(|t| TableSummary {
            entities: t.entities,
            components: t.columns.iter().map(|c| parsed.components[c.dict_index].name.clone()).collect(),
        })
        .collect();
    Ok(SceneSummary {
        container_version: container.version(),
        chunks: container.chunks().to_vec(),
        components: parsed.components,
        tables,
        has_environment: parsed.environment.is_some(),
    })
}
