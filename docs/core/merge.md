# Snapshot merge — decide file versions without disk writes

**Source:** [`src/core/merge.rs`](../../src/core/merge.rs) · [Core module guide](mod.md)

This module compares base, ours, and theirs one path at a time. It returns clean file choices and unresolved versions; command code handles file writes, index stages, messages, and commits.

## Where this module fits

```mermaid
flowchart LR
    Callers["merge / rebase"] --> Focus["core/merge.rs"]
    Focus --> Dependencies["tree"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [tree](tree.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `Conflict.base / ours / theirs: Option<TreeEntry>` | Keeps each available version; None represents absence or deletion. |
| `MergeResult.merged: TreeMap` | Resolved paths form the candidate snapshot; omitted paths represent deletions. |
| `MergeResult.conflicts: BTreeMap<String, Conflict>` | Keeps unresolved paths in stable order with the evidence callers need. |
| `BTreeSet<&String>` | Union of all snapshot paths avoids missing additions and deletions without cloning keys up front. |

## Functions

### `merge_maps` — Choose clean versions and report conflicts

**Core idea:** A change made by only one side can be selected without reading file bytes.

| | Details |
| --- | --- |
| **Input → output** | Three borrowed TreeMaps → MergeResult. |
| **Steps** | Union paths → if ours=theirs choose either → if base=ours choose theirs → if base=theirs choose ours → otherwise record conflict → insert only present chosen entries. |
| **Called by** | Merge for branch combination; rebase for each replayed change. |
| **Key behavior** | Compares mode and blob ID together. No line-level merge: different changes to separate lines in the same file still conflict. No I/O, reference updates, rename detection, or error result. |

## Example workflow — combining branch snapshots

```mermaid
flowchart LR
    S0["Load three snapshots"] --> S1
    S1["Compare entries per path"] --> S2
    S2["Return clean map and conflicts"] --> S3
    S3["Command applies or stops"]
```

| Comparison | Result |
| --- | --- |
| Ours equals theirs | Keep their shared version, including a shared deletion. |
| Only theirs differs from base | Take theirs. |
| Only ours differs from base | Keep ours. |
| Both differ from base and each other | Return a conflict with available versions. |

**Different callers:** merge records conflict stages and may write markers. Rebase returns an error on conflicts before its final checkout. Neither behavior is implemented inside this module.
