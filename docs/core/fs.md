# Filesystem — collect paths and materialize bytes

**Source:** [`src/core/fs.rs`](../../src/core/fs.rs) · [Core module guide](mod.md)

Small filesystem operations shared by commands, the index, and working-tree application live here. File selection uses the root .pitignore; metadata helpers translate Unix file modes.

## Where this module fits

```mermaid
flowchart LR
    Callers["add / status / index / rm / restore / merge / worktree"] --> Focus["core/fs.rs"]
    Focus --> Dependencies["ignore"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [ignore](ignore.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `BTreeSet<PathBuf>` | Deduplicates collected path values and provides stable ordering; paths are not canonicalized. |
| `PitIgnore` | Supplies selection rules while walking discovered children. |
| `fs::Metadata` | Unix metadata supplies file type and executable bits. |
| `u32 mode` | Git-style mode distinguishes ordinary, executable, and symbolic-link entries. |

## Functions

### `normalize_path` — Convert paths to stored spelling

**Core idea:** Use one spelling for a leading dot component and path separators.

| | Details |
| --- | --- |
| **Input → output** | &Path → String. |
| **Steps** | Strip leading . path component → lossy string conversion → replace backslashes with slashes. |
| **Called by** | IndexEntry::from_file; fs traversal; status; rm; restore. |
| **Key behavior** | Does not canonicalize, reject absolute paths, or resolve .. components. |

### `collect_files_inner` — Walk a selected path recursively

**Core idea:** Filter discovered paths while preserving the explicit-argument exception.

| | Details |
| --- | --- |
| **Input → output** | Path + ignore rules + explicit flag + mutable set → Result<(), String>. |
| **Steps** | Require existence → skip .pit directories → apply ignore unless explicit → insert files → recurse into directories with explicit=false. |
| **Called by** | collect_files and recursive calls. |
| **Key behavior** | Uses exists/is_dir/is_file, which follow symlinks. No cycle detection. Pruned ignored directories are not searched for later negated rules. |

### `collect_files` — Collect one selected path

**Core idea:** Load the shared rules once for this selected root.

| | Details |
| --- | --- |
| **Input → output** | Path + mutable BTreeSet<PathBuf> → Result<(), String>. |
| **Steps** | Load .pitignore from current directory → call inner walker with explicit=true. |
| **Called by** | Add and status. |
| **Key behavior** | Separate calls reload rules. Explicit files bypass ignore; .pit directories are always excluded. |

### `file_mode` — Read the repository file mode

**Core idea:** Translate filesystem details into the small set of stored modes.

| | Details |
| --- | --- |
| **Input → output** | &Metadata → u32. |
| **Steps** | Symlink → 120000; otherwise any executable bit → 100755; otherwise → 100644. |
| **Called by** | Index entry construction and disk comparison. |
| **Key behavior** | Unix-specific metadata extension. Caller chooses whether metadata follows a symlink. |

### `write_bytes` — Write content and permissions

**Core idea:** Centralize parent creation and ordinary-file writes.

| | Details |
| --- | --- |
| **Input → output** | Path + bytes + mode → Result<(), String>. |
| **Steps** | Create nonempty parent path → write bytes → set 0755 for 100755, otherwise 0644. |
| **Called by** | worktree::write_blob; merge conflict-marker writing. |
| **Key behavior** | Does not create symbolic links, even for mode 120000. Writes are direct and may partially complete before an error. |

### `remove_empty_parents` — Clean up empty parent folders

**Core idea:** Remove leftover folders after deleting a file.

| | Details |
| --- | --- |
| **Input → output** | Removed file path → (). |
| **Steps** | Walk parent chain → stop at . or empty path → remove directory → stop at first failure. |
| **Called by** | worktree::apply_tree. |
| **Key behavior** | Silently stops for nonempty directories or any removal failure; it does not delete folder contents. |

## Example workflow — pit add files

```mermaid
flowchart LR
    S0["add selects directory"] --> S1
    S1["Load .pitignore"] --> S2
    S2["Walk discovered children"] --> S3
    S3["Collect unique paths"] --> S4
    S4["add reads and stages bytes"]
```

**Boundary:** selection does not stage anything. The add command writes blobs and index entries after collection succeeds.
