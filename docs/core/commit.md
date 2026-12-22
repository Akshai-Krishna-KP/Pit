# Commit — connect a snapshot to its history

**Source:** [`src/core/commit.rs`](../../src/core/commit.rs) · [Core module guide](mod.md)

A commit stores a root tree ID, parent IDs, identities, and a message. This module reads and writes that record; it does not build trees, choose identities, or update branches.

## Where this module fits

```mermaid
flowchart LR
    Callers["commands / tree / graph"] --> Focus["core/commit.rs"]
    Focus --> Dependencies["objects"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [objects](objects.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `Commit.tree: String` | Root tree ID selects the saved directory snapshot. |
| `Commit.parents: Vec<String>` | Zero parents for a root, one for ordinary history, multiple for a merge; order is preserved. |
| `Commit.author / committer: String` | Raw identity headers preserve names, emails, timestamps, and offsets for reuse. |
| `Commit.message: String` | Message text, stored separately from headers. |
| `Vec<u8> / String` | Object bytes are decoded as UTF-8 before parsing headers. |

## Functions

### `Commit::write` — Save a commit record

**Core idea:** Serialize a record after its tree and parents are known.

| | Details |
| --- | --- |
| **Input → output** | Commit + objects directory → Result<String, String> containing object ID. |
| **Steps** | Build tree header → append parents in order → append author and committer → write_message_object as Commit. |
| **Called by** | Commit and merge commands; rebase for replacement commits. |
| **Key behavior** | Does not verify that referenced tree or parent objects exist. The object writer adds the message separator and final newline. |

### `read_commit` — Read a commit into usable fields

**Core idea:** Separate history metadata from the message once for all callers.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + object ID → Result<Commit, String>. |
| **Steps** | Read object → require Commit → decode UTF-8 → split at first blank line → scan known headers → require tree. |
| **Called by** | Tree loading; graph walks; log; commit same-tree check; reset revision resolution; detached switch validation; rebase. |
| **Key behavior** | Collects all parents. Missing author/committer becomes an empty string; missing message separator yields an empty message. Unknown headers are ignored and are not preserved when rewriting. |

## Example workflow — pit commit -m message

```mermaid
flowchart LR
    S0["Command builds a tree"] --> S1
    S1["Commit::write builds headers"] --> S2
    S2["objects stores record"] --> S3
    S3["Command advances reference"]
```

**Reading example:** log calls `read_commit`, displays author and message, then follows the first parent. Graph traversal can follow every parent instead.
