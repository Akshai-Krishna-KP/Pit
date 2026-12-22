# Add — select file versions for the next commit

**Handler:** [`src/commands/add.rs`](../../src/commands/add.rs) · [Command guide](mod.md)

Add saves the current bytes of selected files as blobs and records their IDs in the staging index. A later commit uses those versions even if the files are edited again.

## From the user's terminal

**Before running:** use an initialized repository and select existing files or directories.

```bash
pit add notes.txt
pit add src docs
```

Paths can name individual files or whole directories. Each processed file prints `Stored <path> -> <object ID>`. The command saves the index after processing the full set.

> [!NOTE]
> Add does not stage deletions by walking a directory. Remove a tracked path from staging through the removal command.

## Execution flow

```mermaid
flowchart LR
    S0["Collect selected paths"] --> S1
    S1["Load index"] --> S2
    S2["Store blobs"] --> S3
    S3["Build file entries"] --> S4
    S4["Save index"]
```

## Functions and control flow

### `run(files)` — collect first, stage second

`main` passes the parsed path vector by reference. The handler returns `Result<(), String>` so failures go through the CLI's common error path.

First, it calls `collect_files` for every argument. The shared `BTreeSet` prevents the same path spelling from being processed twice when arguments overlap. Traversal applies the root ignore rules to discovered children, while an explicitly named file bypasses those rules.

After collection succeeds, `Index::load` reads `.pit/index`. For each collected file, the handler reads its full bytes and calls `write_object` with `ObjectType::Blob`. The returned raw ID identifies that stored content.

`IndexEntry::from_file` combines the supplied ID with the path, mode, and current disk metadata. `upsert` replaces an existing stage-zero entry for the path or appends one. Only after all files have been processed does `save` persist the new staging state.

**Follow one file:** staging `notes.txt` stores a blob and an entry pointing to it. Editing the disk copy afterward changes neither the blob nor that entry. Running add again selects the newer bytes.

## How core modules take part

**[fs](../core/fs.md)** — `collect_files` expands directories, and entry construction uses its path and mode helpers. `ignore` participates indirectly through traversal.

**[objects](../core/objects.md)** — `write_object` stores Blob objects and reuses an existing object with the same ID.

**[index](../core/index.md)** — `load`, `IndexEntry::from_file`, `upsert`, and `save` manage the staged versions.

**[ignore](../core/ignore.md)** — The filesystem walker loads `.pitignore` and asks which discovered paths to skip.

## Data carried through the command

| Value | Purpose |
| --- | --- |
| `BTreeSet<PathBuf>` | Sorted selected paths with duplicate path values removed. |
| `Vec<u8>` | Full contents of one file at a time. |
| `[u8; 20]` / hexadecimal ID | Raw ID for the index; readable spelling for output. |
| `IndexEntry` | Stored version plus working-file metadata. |

The set is built before index updates begin. Blob storage happens before entry construction, so an entry never needs to contain the file's actual bytes.

## Repository changes and output

Adds loose blobs under `.pit/objects/` and rewrites `.pit/index`. Working files and HEAD are unchanged. No arguments currently means loading and saving the index without selecting files; it does not mean “stage everything.”

## When the command cannot finish

Missing paths, directory-read failures, unreadable files, metadata failures, and storage errors return to `main`, which prints `Error: ...` and exits with code 1. Earlier blobs may already exist even though the final index was not saved. A printed Stored line therefore reports that file processing, not completion of the whole operation.
