# Rm — stage removal and optionally delete the disk copy

**Handler:** [`src/commands/rm.rs`](../../src/commands/rm.rs) · [Command guide](mod.md)

Rm removes selected paths from staging. Unless --cached is given, it also deletes their current disk copies.

## From the user's terminal

**Before running:** use an initialized repository and select paths present in the index.

```bash
pit rm notes.txt
pit rm --cached local.conf
```

--cached keeps the file on disk while removing its staged entry. Each processed path prints `rm <path>` with the path quoted.

> [!WARNING]
> Without --cached, local edits in a tracked file can be deleted without a content check.

## Execution flow

```mermaid
flowchart LR
    S0["Load index"] --> S1
    S1["Require tracked path"] --> S2
    S2["Remove index entries"] --> S3
    S3["Delete disk file unless cached"] --> S4
    S4["Save index"]
```

## Functions and control flow

### `run(files, cached)` — remove selected tracked entries

`main` supplies a slice and flag; the handler returns `Result<(), String>`. It requires at least one argument, loads staging, and normalizes each selected path.

Before touching the disk copy, it requires an index entry for that normalized name. `Index::remove` removes all stages of the path in memory. Without --cached, an existing disk path is removed with `std::fs::remove_file`; absent disk files need no further removal.

After printing each path, the handler saves the index once. For a committed file, its absence from the index is the staged deletion a later commit will record. Removing a newly added file merely removes its staged addition.

There is no directory expansion or recursive removal. Matching a tracked path is also the only content-related check: the handler does not compare disk bytes with staged or committed versions before deleting them.

## How core modules take part

**[fs](../core/fs.md)** — `normalize_path` converts argument spelling for index lookup. Disk deletion itself uses std::fs directly.

**[index](../core/index.md)** — `load`, `remove`, and `save` persist the staged removal.

## Data carried through the command

`Index.entries` is checked for path membership regardless of stage. The normalized string is used for lookup and display; the original `Path` is used for disk deletion. The cached flag controls only that deletion step.

## Repository changes and output

Rewrites `.pit/index` and, normally, removes disk files. Does not remove stored blobs, rewrite commits, move HEAD, or clean up empty parent folders.

## When the command cannot finish

No files, an untracked argument, permission errors, or an index-save failure return through `main`. Earlier files may already have been deleted or printed even when the final index is not saved. The command does not roll those deletions back.
