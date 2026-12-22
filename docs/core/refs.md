# References — name commits and resolve HEAD

**Source:** [`src/core/refs.rs`](../../src/core/refs.rs) · [Core module guide](mod.md)

Branches and tags are small files naming object IDs. HEAD either follows a branch or directly names a detached commit. These helpers manage loose reference files; command code decides when pointers should move.

## Where this module fits

```mermaid
flowchart LR
    Callers["branch / commit / status / log / switch / merge / rebase / reset / restore / diff / tag"] --> Focus["core/refs.rs"]
    Focus --> Dependencies["Rust standard library"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** This module has no dependency on another core module.

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `(Option<String>, Option<String>)` | resolve_head returns the symbolic reference, if any, and commit ID, if any; supports an unborn branch. |
| `Vec<String>` | Reference names collected recursively and sorted for stable listing. |
| `Path / relative name strings` | Combine an explicit metadata directory with HEAD or refs/... paths. |
| `40-character ID strings` | Reference contents name stored objects without loading their bodies. |

## Functions

### `resolve_head` — Read the current reference and commit

**Core idea:** Distinguish symbolic, detached, and unborn HEAD states.

| | Details |
| --- | --- |
| **Input → output** | Pit directory → Result<(Option<String>, Option<String>), String>. |
| **Steps** | Read and trim HEAD → for ref: read its file if present → missing/empty ref yields no commit → otherwise accept a 40-character detached value. |
| **Called by** | Branch, commit, status, log, switch, merge, rebase, reset, restore, staged diff, and tag. |
| **Key behavior** | Only loose refs and one symbolic level. Detached values are length-checked; symbolic target contents are not validated as object IDs. |

### `collect_refs` — Walk nested reference folders

**Core idea:** Preserve slash-separated branch and tag names.

| | Details |
| --- | --- |
| **Input → output** | Directory + prefix + mutable names vector → Result<(), String>. |
| **Steps** | Return if not directory → read entries → build relative names → recurse into directories → append file names. |
| **Called by** | list_refs and recursive calls; private helper. |
| **Key behavior** | Lists files without checking their contents or filtering lock files. Does not inspect packed-refs. |

### `list_refs` — Return sorted names beneath a folder

**Core idea:** Offer one listing implementation for branches and tags.

| | Details |
| --- | --- |
| **Input → output** | Reference folder → Result<Vec<String>, String>. |
| **Steps** | Collect recursively with empty prefix → sort names. |
| **Called by** | list_branches; tag command. |
| **Key behavior** | Missing directory produces an empty list. Names are relative to the supplied folder. |

### `list_branches` — List local branch names

**Core idea:** Select the standard heads folder.

| | Details |
| --- | --- |
| **Input → output** | Pit directory → Result<Vec<String>, String>. |
| **Steps** | Call list_refs on refs/heads. |
| **Called by** | Branch command. |
| **Key behavior** | Returns names only, without branch tips or HEAD markers. |

### `write_ref` — Write a reference value

**Core idea:** Centralize reference directory creation and newline termination.

| | Details |
| --- | --- |
| **Input → output** | Pit directory + relative name + value → Result<(), String>. |
| **Steps** | Join path → create parent directories → write value plus newline. |
| **Called by** | update_head_ref; create_branch; switch for symbolic HEAD; tag creation. |
| **Key behavior** | Overwrites directly without locking, validation, or reflog. Caller is responsible for supplied names and values. |

### `update_head_ref` — Advance the selected pointer

**Core idea:** Keep symbolic HEAD attached while moving its branch tip.

| | Details |
| --- | --- |
| **Input → output** | Pit directory + optional HEAD reference + commit ID → Result<(), String>. |
| **Steps** | Choose supplied reference name, or HEAD for detached state → write_ref. |
| **Called by** | Commit; merge; rebase; reset; detached switch. |
| **Key behavior** | Does not apply files or rebuild the index; those steps belong to the caller. |

### `validate_branch_name` — Apply basic name checks

**Core idea:** Reject the limited invalid forms Pit currently recognizes.

| | Details |
| --- | --- |
| **Input → output** | Branch name → Result<(), String>. |
| **Steps** | Reject empty names, leading/trailing slash, .., spaces, and backslashes. |
| **Called by** | create_branch; private helper. |
| **Key behavior** | Not the full Git refname grammar and not called by every reference operation. |

### `create_branch` — Create a branch at a supplied ID

**Core idea:** Create a name without switching working files.

| | Details |
| --- | --- |
| **Input → output** | Pit directory + name + commit ID → Result<(), String>. |
| **Steps** | Validate name → reject existing refs/heads/name → write_ref. |
| **Called by** | Branch command; switch -c. |
| **Key behavior** | Does not verify the target object. Existence checking and writing are not atomic. |

### `delete_branch` — Remove an inactive branch pointer

**Core idea:** Prevent deletion of the branch HEAD currently follows.

| | Details |
| --- | --- |
| **Input → output** | Pit directory + name → Result<(), String>. |
| **Steps** | Resolve HEAD → reject active branch → require branch file → remove file. |
| **Called by** | Branch command. |
| **Key behavior** | Does not require the branch to be merged, remove objects, update reflogs, or clean parent folders. |

### `read_branch` — Read a local branch tip

**Core idea:** Return a basic reference value for command orchestration.

| | Details |
| --- | --- |
| **Input → output** | Pit directory + branch name → Result<String, String>. |
| **Steps** | Require refs/heads/name → read and trim → require length 40. |
| **Called by** | Switch, merge, rebase, and reset target resolution. |
| **Key behavior** | No hex validation, object existence/type check, symbolic branch resolution, or packed-ref fallback. |

## Example workflow — advancing a branch after commit

```mermaid
flowchart LR
    S0["Read symbolic HEAD"] --> S1
    S1["Find refs/heads/main"] --> S2
    S2["Save new commit separately"] --> S3
    S3["update_head_ref writes branch tip"] --> S4
    S4["HEAD still follows main"]
```

**Unborn branch:** after `pit start`, HEAD names main but its branch file does not exist yet. `resolve_head` returns a reference name and no commit rather than treating that state as an error.
