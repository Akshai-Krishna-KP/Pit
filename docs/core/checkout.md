# Checkout — move safely between snapshots

**Source:** [`src/core/checkout.rs`](../../src/core/checkout.rs) · [Core module guide](mod.md)

This module coordinates snapshot loading, selected local-change checks, working-file updates, and index rebuilding. It does not move HEAD; the command does that after checkout succeeds.

## Where this module fits

```mermaid
flowchart LR
    Callers["switch / merge / rebase"] --> Focus["core/checkout.rs"]
    Focus --> Dependencies["index / tree / worktree"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [index](index.md), [tree](tree.md), [worktree](worktree.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `RepoPaths` | Supplies object and index locations; keeps path construction outside checkout. |
| `TreeMap` | Old and target snapshots allow path-by-path comparisons without reading every blob. |
| `Index / stage-zero map` | Provides staged IDs and cached working-file details for local-change checks. |
| `Option<&str>` | Represents an absent current commit before a first snapshot. |

## Functions

### `checkout_commit` — Check changes, apply files, rebuild staging

**Core idea:** Compare the affected paths before starting disk changes.

| | Details |
| --- | --- |
| **Input → output** | Repository paths + optional current ID + target ID → Result<(), String>. |
| **Steps** | Load both trees → load index → inspect changed tracked paths → reject target paths occupied outside the normal index → apply_tree → from_worktree → save. |
| **Called by** | Switch for existing branches and detached commits; merge and rebase for fast-forward paths; rebase after replay. |
| **Key behavior** | No HEAD update or rollback. Only changed current-tree paths with normal index entries receive staged/working checks. Nonzero stages are omitted; these checks do not cover every local-change case. Errors after application begins can leave partial disk changes. |

## Example workflow — pit switch feature

```mermaid
flowchart LR
    S0["Load snapshots and index"] --> S1
    S1["Check affected paths"] --> S2
    S2["Apply target files"] --> S3
    S3["Rebuild index"] --> S4
    S4["Command moves HEAD"]
```

**Responsibility boundary:** [worktree](worktree.md) performs writes and removals; checkout adds coordination and checks. It does not guarantee preservation of every staged addition or deletion. Unchanged snapshot entries may keep local disk contents while the rebuilt index takes their current metadata.
