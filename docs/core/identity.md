# Identity — choose names, email, and commit time

**Source:** [`src/core/identity.rs`](../../src/core/identity.rs) · [Core module guide](mod.md)

Commit, merge, rebase, and annotated tags share this identity format. Environment variables override configuration; the result includes the current time with a UTC offset.

## Where this module fits

```mermaid
flowchart LR
    Callers["commit / merge / rebase / tag"] --> Focus["core/identity.rs"]
    Focus --> Dependencies["config"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** Related modules: [config](config.md).

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `(String, String)` | Name and email are resolved separately so each may come from a different source. |
| `lookup closure` | Applies the same environment/config precedence to each identity field. |
| `SystemTime / UNIX_EPOCH` | Produces the current timestamp in seconds. |
| `String identity` | Header-ready name, email, timestamp, and offset in one value. |

## Functions

### `current_identity` — Format the current identity

**Core idea:** Combine configured identity fields with a recording time.

| | Details |
| --- | --- |
| **Input → output** | Pit metadata directory → Result<String, String>. |
| **Steps** | read_author → calculate seconds since Unix epoch → format Name <email> timestamp +0000. |
| **Called by** | Commit and merge for both identities; rebase for committer while preserving original author; annotated tag for tagger. |
| **Key behavior** | Always writes +0000, not the machine local offset. A clock before the Unix epoch produces an error. |

### `read_author` — Resolve name and email

**Core idea:** Use one precedence chain independently for each required field.

| | Details |
| --- | --- |
| **Input → output** | Pit metadata directory → Result<(String, String), String>. |
| **Steps** | Derive local config path → try nonempty PIT_AUTHOR_NAME / PIT_AUTHOR_EMAIL → local user settings → global settings → error if absent. |
| **Called by** | current_identity only; private helper. |
| **Key behavior** | Empty environment values fall back to config. Empty config values are accepted. Does not validate email syntax or use Git author variables. |

## Example workflow — identity for pit commit

```mermaid
flowchart LR
    S0["PIT_AUTHOR variables"] --> S1
    S1["Fallback to local then global config"] --> S2
    S2["Require name and email"] --> S3
    S3["Add current UTC timestamp"]
```

**Example format:** `Alex <alex@example.com> 1700000000 +0000` illustrates the layout; the actual timestamp comes from the system clock.
