# Ignore rules — filter discovered working paths

**Source:** [`src/core/ignore.rs`](../../src/core/ignore.rs) · [Core module guide](mod.md)

This module parses the root .pitignore and answers whether a path matches its ordered rules. The filesystem walker decides when to ask and whether to descend into a directory.

## Where this module fits

```mermaid
flowchart LR
    Callers["fs file collection"] --> Focus["core/ignore.rs"]
    Focus --> Dependencies["Rust standard library"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** This module has no dependency on another core module.

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `IgnoreRule.pattern: String` | Pattern after removing leading !, trailing /, and leading / markers. |
| `IgnoreRule.negated / dir_only / anchored` | Flags control re-inclusion, directory matching, and root-relative matching. |
| `PitIgnore.rules: Vec<IgnoreRule>` | File order matters because the last matching rule wins. |
| `Vec<char> and cursor positions` | Wildcard matching works on characters and remembers the most recent star for retrying. |

## Functions

### `PitIgnore::load` — Parse rules in file order

**Core idea:** Separate rule markers from the pattern once.

| | Details |
| --- | --- |
| **Input → output** | Root directory → PitIgnore. |
| **Steps** | Read root/.pitignore or empty text → trim lines → skip blanks and # comments → strip !, trailing /, leading / → keep nonempty patterns. |
| **Called by** | fs::collect_files. |
| **Key behavior** | Missing or unreadable file yields no rules. No nested ignore files, escaping, or full Git ignore grammar. |

### `PitIgnore::is_ignored` — Apply rules to one path

**Core idea:** Keep checking so later matches override earlier ones.

| | Details |
| --- | --- |
| **Input → output** | Normalized relative path + is_dir → bool. |
| **Steps** | Choose basename → for each rule skip unsuitable directory-only rules → match full path for anchored/slash patterns or basename otherwise → set ignored to !negated. |
| **Called by** | fs::collect_files_inner for discovered paths. |
| **Key behavior** | Only decides for the given path. A negation cannot bring back children of a directory the walker already skipped. |

### `wildcard_match` — Match question marks and stars

**Core idea:** Retry the latest star with a longer match when direct matching fails.

| | Details |
| --- | --- |
| **Input → output** | Pattern + text → bool. |
| **Steps** | Build character vectors → advance literal/? matches → remember * → on mismatch expand saved star → accept only trailing stars after text ends. |
| **Called by** | PitIgnore::is_ignored; private helper. |
| **Key behavior** | ? matches one character and * any number, including slashes in full-path matching. No special ** or character-class semantics. |

## Example workflow — build/ in .pitignore

```mermaid
flowchart LR
    S0["Walk discovers build folder"] --> S1
    S1["Check directory-only rule"] --> S2
    S2["Apply later matching rules"] --> S3
    S3["Skip directory or continue walk"]
```

**Explicit paths:** fs bypasses ignore rules for a directly selected file. This policy belongs to [fs](fs.md), not to the matcher.
