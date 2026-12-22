# Configuration — read and update section/key settings

**Source:** [`src/core/config.rs`](../../src/core/config.rs) · [Core module guide](mod.md)

The command layer handles CLI arguments. This module handles simple configuration text and local-before-global lookup. Identity uses the same lookup for user.name and user.email.

## Where this module fits

```mermaid
flowchart LR
    Callers["config command / identity"] --> Focus["core/config.rs"]
    Focus --> Dependencies["Rust standard library"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** This module has no dependency on another core module.

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `Path / PathBuf` | Borrowed paths select a file; an owned path represents the global location. |
| `Option<String>` | A value may be absent; unreadable files are also treated as absent on reads. |
| `Vec<String>` | Keeps unrelated lines while replacing or inserting one setting. |
| `section flags and section_end` | Track the active section and insertion point without building a full config syntax tree. |

## Functions

### `global_config_path` — Find the user configuration file

**Core idea:** Derive a predictable location from HOME.

| | Details |
| --- | --- |
| **Input → output** | No arguments → Option<PathBuf>. |
| **Steps** | Read HOME → append .pitconfig. |
| **Called by** | Config command; effective_config_value. |
| **Key behavior** | Returns None when HOME cannot be read; no filesystem access or file creation. |

### `effective_config_value` — Choose local before global

**Core idea:** Share one precedence rule across callers.

| | Details |
| --- | --- |
| **Input → output** | Local path + section + key → Option<String>. |
| **Steps** | Try local file → on None, derive global path and try that file. |
| **Called by** | Config command for normal reads; identity lookup. |
| **Key behavior** | An empty local value still wins. No environment-variable handling here; identity handles that separately. |

### `parse_config_key` — Split section.key

**Core idea:** Keep argument validation separate from file parsing.

| | Details |
| --- | --- |
| **Input → output** | Key string → Result<(&str, &str), String>. |
| **Steps** | Split at first dot → reject empty section or key. |
| **Called by** | Config command. |
| **Key behavior** | Returns borrowed slices. Additional dots remain in the key; it does not implement the full Git key grammar. |

### `read_config_value` — Find the first matching setting

**Core idea:** Scan only lines inside the exact section header.

| | Details |
| --- | --- |
| **Input → output** | File path + section + key → Option<String>. |
| **Steps** | Read text → skip blanks and #/; comment lines → track section → split key=value → return first matching trimmed value. |
| **Called by** | Config command for global-only reads; effective_config_value. |
| **Key behavior** | Case-sensitive, simple INI-style parsing. No unquoting, includes, or inline-comment parsing. Missing and unreadable files both return None. |

### `write_config_value` — Replace or insert one setting

**Core idea:** Keep other lines while editing the requested section.

| | Details |
| --- | --- |
| **Input → output** | File path + section + key + value → Result<(), String>. |
| **Steps** | Read existing lines → find section and key → replace key or insert before next section → append section if missing → create parents → write whole file. |
| **Called by** | Config command. |
| **Key behavior** | Unreadable input becomes empty content. Writes directly without a lock or atomic replacement; replacement lines use a tab and key = value. Does not escape values. |

## Example workflow — pit config user.name Alex

```mermaid
flowchart LR
    S0["Parse user.name"] --> S1
    S1["Choose local or global file"] --> S2
    S2["Find or insert key"] --> S3
    S3["Write config text"]
```

**Identity link:** [identity](identity.md) first checks PIT_AUTHOR_* variables, then asks this module for configuration values. This module itself never chooses an author.
