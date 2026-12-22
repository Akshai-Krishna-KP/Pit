# Restore — replace working files or unstage changes

**Handler:** [`src/commands/restore.rs`](../../src/commands/restore.rs) · [Command guide](mod.md)

Restore has two sources: ordinary restore copies from the index to disk; --staged copies committed state into the index. The selected direction determines which state changes.

## From the user's terminal

**Before running:** use an initialized repository and name individual tracked or staged paths.

```bash
pit restore notes.txt
pit restore --staged notes.txt
```

One or more file arguments are required. Successful execution is silent. --staged keeps working contents while replacing their staged selection.

> [!WARNING]
> Ordinary restore replaces local file contents with their staged versions. It does not recover unstaged edits after overwriting them.

## Execution flow

```mermaid
flowchart LR
    S0["Load index"] --> S1
    S1["Choose source: index or HEAD"] --> S2
    S2["Resolve selected paths"] --> S3
    S3["Write files or edit entries"] --> S4
    S4["Save index only for staged mode"]
```

## Functions and control flow

### `run(files, staged)` — choose the destination

The handler takes a file slice and flag, returning `Result<(), String>`. It rejects an empty list and loads the index once. Path normalization keeps its lookups consistent with stored entry names; arguments are not expanded into directory trees.

With --staged, it resolves HEAD and loads its snapshot, using an empty map before the first commit. A path in HEAD gets a stage-zero `IndexEntry::from_object` with the committed mode and blob ID. The empty cache avoids associating those bytes with unrelated disk metadata. `upsert` installs that entry in memory.

If the path is absent from HEAD but present in staging, `remove` unstages every entry for it. A path in neither source is an error. The index is saved once all selected paths have been handled.

Ordinary restore instead looks for a stage-zero index entry per path. `write_blob` reads that stored version and writes it to the supplied disk path. It can recreate a missing file and its parent directories. This path does not save the index or move HEAD.

## How core modules take part

**[index](../core/index.md)** — Loads staging; staged mode constructs/replaces/removes entries and saves them.

**[fs](../core/fs.md)** — `normalize_path` supplies lookup spelling; file-writing helpers participate indirectly.

**[refs](../core/refs.md)** — Staged mode resolves the committed source.

**[tree](../core/tree.md)** — Loads HEAD into a map, indirectly reading commit and tree objects.

**[worktree](../core/worktree.md)** — Ordinary mode calls `write_blob`, which uses objects and fs to restore bytes.

## Data carried through the command

`files: &[String]` preserves the requested order. `TreeMap` is needed only for --staged. A normal `IndexEntry` supplies mode and ID for disk writing. The two modes share index loading but do not share the same destination.

## Repository changes and output

Ordinary mode overwrites selected working files; --staged rewrites `.pit/index`. Neither creates commits or updates references. A newly added file unstaged from an empty HEAD remains on disk.

## When the command cannot finish

Unknown paths, conflict-only paths in ordinary mode, missing objects, and write errors stop the command. In --staged mode a later invalid path prevents the final save; ordinary mode may already have restored earlier files. `upsert` does not clear nonzero conflict stages, so staged restore is not a general conflict resolver.
