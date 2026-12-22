# Core modules — shared version-control building blocks

**Source:** [`src/core/mod.rs`](../../src/core/mod.rs)

`mod.rs` exposes the reusable parts of Pit through `pub mod` declarations. Commands orchestrate these modules; core modules do not call command handlers.

## Module map

| Module | Responsibility |
| --- | --- |
| [checkout](checkout.md) | Coordinate snapshot checks, file application, and index rebuilding. |
| [commit](commit.md) | Read and write snapshot history records. |
| [config](config.md) | Read and update simple local/global settings. |
| [fs](fs.md) | Collect files, normalize path spelling, handle modes and writes. |
| [graph](graph.md) | Traverse parents and select first-parent replay order. |
| [identity](identity.md) | Resolve author settings and format timestamped identities. |
| [ignore](ignore.md) | Parse and match root .pitignore rules. |
| [index](index.md) | Maintain staged entries and the binary staging file. |
| [merge](merge.md) | Compare three snapshots and return choices or conflicts. |
| [objects](objects.md) | Read and write compressed loose objects. |
| [refs](refs.md) | Resolve HEAD and manage branch/tag pointers. |
| [tree](tree.md) | Translate stored directory objects and flat snapshot maps. |
| [worktree](worktree.md) | Apply saved file contents to the working directory. |

## How the pieces connect

```mermaid
flowchart TD
    Commands["Command handlers"] --> Checkout["checkout"]
    Commands --> Index["index"]
    Commands --> Refs["refs"]
    Commands --> Identity["identity"]
    Commands --> Graph["graph"]
    Commands --> Merge["merge"]
    Checkout --> Index
    Checkout --> Tree["tree"]
    Checkout --> Worktree["worktree"]
    Graph --> Commit["commit"]
    Tree --> Commit
    Commit --> Objects["objects"]
    Tree --> Objects
    Index --> Objects
    Index --> FS["fs"]
    Worktree --> Objects
    Worktree --> FS
    FS --> Ignore["ignore"]
    Identity --> Config["config"]
    Merge -. "snapshot types" .-> Tree
```

This diagram highlights the shared call paths, not every direct command import. `TreeMap` also supplies snapshot types to index and worktree; those type dependencies do not call tree serialization.

## Functions and data structures

This file defines **no functions, structs, enums, or aliases**. Each `pub mod name;` makes the corresponding file available under `crate::core::name`. Repository paths come from `RepoPaths` in [`src/lib.rs`](../../src/lib.rs), outside this module directory.

## Example workflow — stage, commit, inspect

```mermaid
flowchart LR
    Add["add: fs selects files"] --> Blob["objects stores blobs"]
    Blob --> Index["index saves staged IDs"]
    Index --> Tree["commit command: tree saves snapshot"]
    Tree --> Record["commit saves history record"]
    Record --> Refs["refs advances branch"]
    Refs --> Status["status compares HEAD, index, disk"]
```

**Three separate states:** HEAD selects the committed snapshot; the index selects the next staged snapshot; the working tree contains current disk files. Core modules help compare or update those states, while commands choose the operation order and user-facing output.
