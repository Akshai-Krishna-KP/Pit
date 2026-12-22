# Working tree — apply stored versions to disk

**Source:** [`src/core/worktree.rs`](../../src/core/worktree.rs) · [Core module guide](mod.md)

This module performs file writes and removals for an already chosen snapshot. It does not decide which branch to use, protect local changes, rebuild the index, or move HEAD.

## Where this module fits

```mermaid
flowchart LR
    Callers["checkout / reset / merge / restore"] --> Focus["core/worktree.rs"]
    Focus --> Dependencies["fs / objects / tree"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [fs](fs.md), [objects](objects.md), [tree](tree.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `TreeMap current / target` | Path-to-version maps identify removals, additions, and changed file versions. |
| `overwrite: bool` | Hard reset requests rewriting even entries unchanged between snapshots. |
| `mode + raw blob ID` | Selects content from object storage and passes permissions to the filesystem helper. |
| `Path` | Writes use the provided path or snapshot path relative to the current directory. |

## Functions

### `write_blob` — Materialize a saved file version

**Core idea:** Connect object reading to filesystem writing.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + destination + mode + ID → Result<(), String>. |
| **Steps** | read_blob verifies Blob type and returns bytes → fs::write_bytes creates parents, writes content, and sets permissions. |
| **Called by** | Restore for selected staged files; apply_tree for snapshot application. |
| **Key behavior** | Does not update index or HEAD. Symbolic-link modes still use ordinary-file writing through fs::write_bytes. |

### `apply_tree` — Apply a target snapshot

**Core idea:** Delete missing target paths first, then write target versions as needed.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + current map + target map + overwrite flag → Result<(), String>. |
| **Steps** | For current paths absent from target, remove existing files and empty parents → for each target path, skip only if unchanged, present, and overwrite=false → otherwise write_blob. |
| **Called by** | Checkout; hard reset with overwrite=true; merge for clean merged paths. |
| **Key behavior** | No safety checks, transaction, or rollback. Unchanged missing files are restored. Untracked files outside affected paths remain. File/directory shape changes and I/O errors can stop a partially applied update. |

## Example workflow — hard-reset application

```mermaid
flowchart LR
    S0["Caller chooses snapshot"] --> S1
    S1["Remove deleted paths"] --> S2
    S2["Write new or changed blobs"] --> S3
    S3["Caller rebuilds index"] --> S4
    S4["Caller updates reference"]
```

**Why overwrite matters:** checkout normally reuses a file whose committed entry is unchanged. Hard reset passes true so those files are rewritten too, discarding local edits. See [checkout](checkout.md) for the separate preflight checks.
