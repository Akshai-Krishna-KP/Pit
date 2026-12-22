# Trees — translate directory snapshots and flat maps

**Source:** [`src/core/tree.rs`](../../src/core/tree.rs) · [Core module guide](mod.md)

Commands compare complete paths in a flat map, while stored tree objects describe one directory at a time. This module translates between those views and uses commit records to find snapshot roots.

## Where this module fits

```mermaid
flowchart LR
    Callers["commit / status / diff / merge / rebase / reset / restore / checkout"] --> Focus["core/tree.rs"]
    Focus --> Dependencies["commit / objects"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [commit](commit.md), [objects](objects.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `TreeEntry = (u32, [u8; 20])` | Mode plus blob ID; enough to identify a file version without index metadata. |
| `TreeMap = BTreeMap<String, TreeEntry>` | Sorted complete paths make snapshot comparisons and deterministic iteration straightforward. |
| `TreeNode::Blob { mode, sha1 }` | Temporary leaf representing a file while constructing stored directory trees. |
| `TreeNode::Dir(BTreeMap<String, TreeNode>)` | Nested children let each folder be written as its own tree object. |
| `Vec<u8> / parser cursor` | Binary tree entries mix readable mode/name fields with fixed-width raw IDs. |

## Functions

### `flatten_tree` — Expand a stored tree into full paths

**Core idea:** Carry a prefix through recursive directory reads.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + tree ID + prefix + mutable TreeMap → Result<(), String>. |
| **Steps** | Require Tree object → parse octal mode and zero-terminated name → read 20-byte ID → build full path → recurse for mode 40000, otherwise insert file entry. |
| **Called by** | load_tree_map and recursive calls. |
| **Key behavior** | Checks separators, UTF-8 names, modes, and truncated IDs. Only the exact text 40000 selects directory recursion. Does not load blob bodies or validate every referenced object type. |

### `insert_path` — Build nested nodes from path parts

**Core idea:** Share parent directory nodes across files.

| | Details |
| --- | --- |
| **Input → output** | Mutable directory map + path components + mode + ID → Result<(), String>. |
| **Steps** | Empty parts do nothing → final part inserts Blob → otherwise create/reuse Dir and recurse → error if an intermediate node is a Blob. |
| **Called by** | write_tree_from_map and recursive calls. |
| **Key behavior** | A final-component insert replaces an existing node. Input paths are not normalized or validated here. |

### `write_tree` — Save child directories before parents

**Core idea:** A parent needs each child tree ID before it can be serialized.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + node map → Result<[u8; 20], String>. |
| **Steps** | Sort with directories compared as name/ → emit octal mode and zero-terminated name → recurse for child directories → append raw IDs → write_object as Tree. |
| **Called by** | write_tree_from_map and recursive calls. |
| **Key behavior** | Ordering uses raw name bytes and directory suffixes to match the stored format. Writes tree objects only, without verifying file blob IDs. |

### `write_tree_from_map` — Store a flat snapshot

**Core idea:** Convert complete paths to nested nodes before serialization.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + TreeMap → Result<[u8; 20], String>. |
| **Steps** | Create root map → split each path on / → insert_path → write_tree → return root ID. |
| **Called by** | Commit command; clean merge; each successful rebase replay. |
| **Key behavior** | Empty map writes an empty tree. Does not write commit records, update HEAD, or save the index. |

### `load_tree_map` — Load a commit snapshot or empty state

**Core idea:** Hide commit-to-root-tree lookup from snapshot consumers.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + optional commit ID → Result<TreeMap, String>. |
| **Steps** | Create empty map → if ID exists, read_commit then flatten_tree at empty prefix → return map. |
| **Called by** | Status; staged diff; merge; rebase; reset; staged restore; checkout. |
| **Key behavior** | None is an empty snapshot, useful before the first commit. Supplied IDs must refer to commits, not directly to tree objects. |

## Example workflow — saving src/main.rs in a commit

```mermaid
flowchart LR
    S0["Index produces flat paths"] --> S1
    S1["Split into TreeNode folders"] --> S2
    S2["Write deepest trees"] --> S3
    S3["Write root tree"] --> S4
    S4["Commit records root ID"]
```

**Reverse direction:** loading reads a commit, follows its root tree, and prefixes child names until a complete path such as `src/main.rs` can be added to the map. Blob contents stay in object storage until another module needs them.
