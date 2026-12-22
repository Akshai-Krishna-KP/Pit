# History graph — follow commit parent links

**Source:** [`src/core/graph.rs`](../../src/core/graph.rs) · [Core module guide](mod.md)

History is a graph because merge commits have several parents. These helpers answer reachability questions and collect a simplified replay order without touching working files or references.

## Where this module fits

```mermaid
flowchart LR
    Callers["merge / rebase"] --> Focus["core/graph.rs"]
    Focus --> Dependencies["commit"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [commit](commit.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `HashSet<String>` | Tracks visited IDs and supports fast membership checks for shared ancestry. |
| `VecDeque<String>` | First-in, first-out queue visits nearby ancestors before more distant ones. |
| `Vec<String>` | Ordered commit IDs for replay, reversed into oldest-first order. |
| `Option<String>` | A search may finish without finding a shared ancestor. |

## Functions

### `all_ancestors` — Collect reachable history

**Core idea:** Read each reachable commit once even when parent paths converge.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + starting ID → Result<HashSet<String>, String>. |
| **Steps** | Queue start → pop front → skip visited → read commit → queue unvisited parents. |
| **Called by** | Merge and rebase ancestry checks. |
| **Key behavior** | Includes the starting commit itself and follows every parent. Errors reading any visited commit propagate. |

### `find_merge_base` — Find a shared ancestor

**Core idea:** Search backward from theirs against a precomputed set for ours.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + ours ancestor set + theirs ID → Result<Option<String>, String>. |
| **Steps** | Breadth-first queue → skip repeated IDs → return first ID in ours set → otherwise queue parents. |
| **Called by** | Merge and rebase after collecting our ancestors. |
| **Key behavior** | Returns the first shared result in traversal order, not all best merge bases. Complex histories can need a more complete merge-base selection. |

### `collect_commits_since` — Order first-parent commits for replay

**Core idea:** Collect backward, then reverse so earlier changes replay first.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + tip + base IDs → Result<Vec<String>, String>. |
| **Steps** | While current differs from base: append current → read first parent → stop at root → reverse. |
| **Called by** | Rebase. |
| **Key behavior** | Excludes base if reached. Does not follow other merge parents, detect cycles, or report that base was absent from the first-parent chain. |

## Example workflow — rebase history selection

```mermaid
flowchart LR
    S0["Collect ours ancestors"] --> S1
    S1["Search theirs for shared ID"] --> S2
    S2["Collect first-parent changes"] --> S3
    S3["Replay oldest first"]
```

**Two kinds of traversal:** ancestry checks follow all parents; replay collection follows only the first parent. These operations deliberately return different views of history.
