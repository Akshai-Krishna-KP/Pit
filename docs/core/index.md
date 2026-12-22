# Index — Pit's staging area

**Source:** [`src/core/index.rs`](../../src/core/index.rs)

The index holds the file versions intended for the next commit. This module manages those entries, compares them with working files, and persists them in `.pit/index`.

> **Keep the three states separate:** HEAD is the committed snapshot, the index is the staged snapshot, and the working tree contains the files on disk. An index entry points to stored content; it does not contain that content.

## Where this module fits

```mermaid
flowchart LR
    Commands["Command modules"] --> Index["core/index.rs"]
    Checkout["core/checkout.rs"] --> Index
    Index --> FS["core/fs.rs\nPaths and file modes"]
    Index --> Objects["core/objects.rs\nBlob comparison"]
    Index -. "shared type" .-> Tree["core/tree.rs\nTreeMap"]
    Index --> SHA["sha1 crate\nIndex checksum"]
    Index --> Disk["Filesystem\nMetadata and .pit/index"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Index focus;
```

**Left:** callers. **Center:** this module. **Right:** dependencies. `TreeMap` is a type dependency, not a call to tree serialization.

| Caller | Job performed through this module |
| --- | --- |
| [`add`](../../src/commands/add.rs) | Load → build file entries → upsert → save. |
| [`commit`](../../src/commands/commit.rs) | Load → reject unresolved entries → produce a tree map. |
| [`status`](../../src/commands/status.rs) | Compare normal entries with HEAD and working files. |
| [`diff`](../../src/commands/diff.rs) | Select staged versions and detect working-file differences. |
| [`rm`](../../src/commands/rm.rs) | Remove entries → save; the command handles file deletion. |
| [`restore`](../../src/commands/restore.rs) | Read staged versions, or replace/remove entries when unstaging. |
| [`merge`](../../src/commands/merge.rs) | Build the merged index and record conflict stages. |
| [`reset`](../../src/commands/reset.rs) | Rebuild from a tree for mixed reset or working files for hard reset. |
| [`checkout`](../../src/core/checkout.rs) | Check for local changes, then rebuild after applying a target tree. |

**Indirect callers:** `switch` and `rebase` use checkout; merge's fast-forward path also uses it. The index module never calls a command module.

## Data structures — what they hold and why

### `IndexEntry` · One path, one stage, one stored version

| Field group | What it represents | Why it exists |
| --- | --- | --- |
| `path: String` | Repository-relative file path. | Lookup and serialization. `from_file` normalizes it; `from_object` accepts it as supplied. |
| `sha1: [u8; 20]` | Staged blob's object ID. | References stored content using the format's fixed-size field. |
| `mode: u32` | Regular, executable, or symlink mode. | Records file-type and executable-bit changes independently of content. |
| `mtime_sec`, `mtime_nsec`, `file_size` | Cached modification time and size. | Helps skip content reads when the fast comparison matches. |
| `ctime_sec`, `ctime_nsec`, `dev`, `ino`, `uid`, `gid` | Additional Unix metadata. | Preserves the version-2 layout; the current disk comparison does not inspect these fields. |
| `flags: u16` | Stage in bits 12–13; capped path length in the lower 12 bits. | Encodes staging level and path length. Other flag semantics are not implemented here. |

| Stage | Meaning |
| ---: | --- |
| `0` | Normal staged version. |
| `1` | Conflict: base version. |
| `2` | Conflict: ours. |
| `3` | Conflict: theirs. |

One conflicted path can have several entries, each with a different stage.

### `Index` · The collection of staged entries

`entries: Vec<IndexEntry>` supports sequential decoding, iteration, and serialization, including multiple stages for a path. The tradeoff is linear lookup in `upsert`. Entries are sorted during `save`, not after every mutation.

### Supporting types

| Type | Role |
| --- | --- |
| `TreeMap` | Shared `BTreeMap<String, (u32, [u8; 20])>`: transfers paths, modes, and blob IDs without stat-cache fields. |
| `BTreeMap<&str, &IndexEntry>` | Sorted, borrowed view of normal entries; avoids cloning entries and path strings. |
| `Vec<u8>` | Serialized bytes for decoding and encoding the index. |
| `&Path` | Explicit filesystem locations; this module does not discover a repository root. |
| `Result<T, String>` | Returns data or an error for the caller to handle. |

## Entry functions

### `IndexEntry::from_object` — Build an entry without touching disk

**Core idea:** Stage a known stored version independently of the working file.

| | Details |
| --- | --- |
| **Input → output** | Path + mode + blob ID + stage → `IndexEntry`. |
| **Steps** | Zero stat fields → encode stage and capped path length → store supplied object metadata. |
| **Called by** | Staged restore; merge's conflict-entry construction; `Index::from_tree`. |
| **Key behavior** | No I/O or path normalization. Zeroed cache fields normally force a content comparison later. |

### `IndexEntry::from_file` — Attach working-file metadata to a blob

**Core idea:** Cache disk metadata for content the caller has already identified.

| | Details |
| --- | --- |
| **Input → output** | File path + supplied blob ID → `Result<IndexEntry, String>`. |
| **Steps** | `symlink_metadata` → normalize path → determine file mode → populate a stage-zero entry. |
| **Called by** | `add`, after writing a blob; `Index::from_worktree`, after files are materialized. |
| **Key behavior** | Reads metadata, not content. The caller must supply the correct blob ID. Metadata failures return an error. |

### `IndexEntry::stage` — Decode the staging level

**Core idea:** Keep the flag layout behind one accessor.

| | Details |
| --- | --- |
| **Input → output** | Entry flags → stage `0`–`3`. |
| **Steps** | Evaluate `(flags >> 12) & 0b11`. No allocation or I/O. |
| **Called by** | `stage_zero`, `to_tree_map`, `upsert`, the sort in `save`, and restore's normal-entry selection. |

### `IndexEntry::matches_disk` — Check metadata first, content second

**Core idea:** Avoid reading file content when the cached metadata already matches.

```mermaid
flowchart LR
    Meta["Read metadata and mode"] --> Match{"Size, mode and\nmtime match cache?"}
    Match -->|Yes| Fast["Return true"]
    Match -->|No| Content["Read file\nCompare blob ID and mode"]
    Content --> Result["Return true or false"]
```

| | Details |
| --- | --- |
| **Input → output** | Entry + working-file path → `Result<bool, String>`. |
| **Called by** | Status: detect unstaged changes. Diff: skip unchanged files. Checkout: check for local edits before overwriting. |
| **Key behavior** | Missing or unreadable paths return errors. The fast path trusts size, mode, and modification time; it does not always inspect content. |

## Index construction and views

### `Index::from_tree` — Stage a snapshot without reading working files

**Core idea:** Build staged state independently of disk state.

| | Details |
| --- | --- |
| **Input → output** | `&TreeMap` → `Index`. |
| **Steps** | Visit each path → call `from_object` with stage `0` → collect entries. |
| **Called by** | Mixed reset, which saves the returned index and leaves working files untouched. |
| **Key behavior** | No filesystem reads or writes; stat fields remain zeroed. |

### `Index::from_worktree` — Rebuild the cache after applying files

**Core idea:** Associate a target snapshot with the working files' current metadata.

| | Details |
| --- | --- |
| **Input → output** | `&TreeMap` → `Result<Index, String>`. |
| **Steps** | Visit each path → call `from_file` with its blob ID → collect, stopping on a metadata error. |
| **Called by** | Checkout, hard reset, and merge after updating files. |
| **Key behavior** | Uses modes observed on disk, not the map's modes. Paths are relative to the current directory. Does not restore files or verify their content against the supplied blob IDs. |

### `Index::stage_zero` — Borrow a view of resolved entries

**Core idea:** Provide sorted path lookup without copying the index.

| | Details |
| --- | --- |
| **Input → output** | `&Index` → `BTreeMap<&str, &IndexEntry>`. |
| **Steps** | Keep stage `0` → borrow path strings and entries → collect into a sorted map. |
| **Called by** | Status, diff, and checkout. |
| **Key behavior** | Omits conflict entries; does not resolve them. The returned view cannot outlive the index. |

### `Index::to_tree_map` — Prepare staged content for a commit

**Core idea:** A commit tree requires resolved versions, without index-only metadata.

| | Details |
| --- | --- |
| **Input → output** | `&Index` → `Result<TreeMap, String>`. |
| **Steps** | Check stages → reject any nonzero stage → clone paths and collect modes/blob IDs. |
| **Called by** | Commit, before `write_tree_from_map` creates stored tree objects. |
| **Key behavior** | Returns the conflicted path in the error. Does not write objects, move HEAD, or include stat-cache fields. |

## Persistence and mutation

### `Index::load` — Decode `.pit/index`

**Core idea:** Recover staging state from the version-2 binary layout.

| | Details |
| --- | --- |
| **Input → output** | Index path → `Result<Index, String>`. |
| **Absent file** | Return an empty index. |
| **Validation** | Read bytes → check minimum size and `DIRC` → verify checksum → require version `2`. |
| **Decoding** | Read entry count → decode each 62-byte fixed portion → read null-terminated path → skip padding to the next eight-byte boundary. |
| **Called by** | Add, commit, status, diff, rm, restore, and checkout. |
| **Implementation details** | Local `read_u32` closure decodes big-endian fields. Paths use `String::from_utf8_lossy`. Extensions are not interpreted. Some unchecked slices can still panic on malformed entries. |

### `Index::upsert` — Replace a normal entry or append one

**Core idea:** Change the staged version in memory before persisting it.

| | Details |
| --- | --- |
| **Input → output** | `&mut Index` + entry → updated in-memory collection. |
| **Steps** | Find the first matching path whose existing stage is `0` → replace it; otherwise append. |
| **Called by** | Add and staged restore, both supplying stage-zero entries. |
| **Key behavior** | Linear search; no sorting or I/O. Checks the existing stage, not the incoming stage. Does not remove conflict stages or enforce uniqueness after direct vector mutations. |

### `Index::remove` — Unstage every version of a path

**Core idea:** Remove a path from staging without deleting its working file.

| | Details |
| --- | --- |
| **Input → output** | `&mut Index` + path → collection without that path. |
| **Steps** | Retain only entries with a different path, removing all stages of the selected path. |
| **Called by** | Rm; staged restore when unstaging a newly added file. |
| **Key behavior** | The caller separately decides whether to delete working files and when to save. |

### `Index::save` — Serialize and replace the index

**Core idea:** Produce deterministic bytes before replacing the destination file.

| | Details |
| --- | --- |
| **Input → output** | `&mut Index` + destination path → `Result<(), String>`. |
| **Ordering** | Sort by raw path bytes, then stage. This also changes the in-memory order. |
| **Encoding** | `DIRC` + version + entry count → big-endian fields → paths and 1–8 padding bytes → checksum. |
| **Writing** | Write to `index_path.with_extension("lock")` → rename over the destination. For `.pit/index`, this is `.pit/index.lock`. |
| **Called by** | Add, rm, staged restore, reset, merge, and checkout. |
| **Key behavior** | Rename avoids a partially serialized destination. No exclusive lock acquisition or `fsync`; concurrent-writer protection and crash durability are incomplete. Optional extensions are not preserved. |

## Example — `pit add notes.txt`

```mermaid
flowchart LR
    Load["1. Load index"] --> Blob["2. Store file as a blob"]
    Blob --> Entry["3. Build IndexEntry"]
    Entry --> Update["4. Upsert entry"]
    Update --> Save["5. Save .pit/index"]
```

| Step | Responsible function | Result |
| ---: | --- | --- |
| 1 | `Index::load` | Existing staged entries, or an empty index. |
| 2 | `core::objects::write_object` | Stored blob and its object ID. The add command supplies file content. |
| 3 | `IndexEntry::from_file` | Path, blob ID, mode, and cached disk metadata. |
| 4 | `Index::upsert` | Updated staging state in memory. |
| 5 | `Index::save` | Staging state persisted to `.pit/index`. |

**Next:** `pit commit` loads this index and calls `to_tree_map`. Commit and tree code then create objects and update the branch; this module only supplies staged state.
