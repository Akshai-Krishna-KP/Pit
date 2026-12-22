# Objects — store and recover saved content

**Source:** [`src/core/objects.rs`](../../src/core/objects.rs) · [Core module guide](mod.md)

Blobs, trees, commits, and annotated tags share one loose-object format. This module handles object headers, IDs, zlib compression, and storage paths; higher layers interpret each body.

## Where this module fits

```mermaid
flowchart LR
    Callers["add / index / diff / merge / tag / commit / tree / worktree"] --> Focus["core/objects.rs"]
    Focus --> Dependencies["Rust standard library"]
    classDef focus fill:#dbeafe,stroke:#2563eb,stroke-width:2px,color:#172554;
    class Focus focus;
```

**Callers → this module → dependencies.** This module has no dependency on another core module.

## Data structures — what they hold and why

| Type or field | Role and reason |
| --- | --- |
| `ObjectType` | Blob, Tree, Commit, and Tag identify the body format; as_str and FromStr translate header words. |
| `[u8; 20] / hex String` | Raw IDs fit binary index/tree fields; 40-character hexadecimal IDs fit names and text headers. |
| `Vec<u8>` | Keeps binary bodies intact through compression and decoding. |
| `PathBuf` | Owns the two-level loose-object location beneath the supplied objects directory. |
| `ZlibEncoder / ZlibDecoder` | flate2 streams translate between stored compressed bytes and original header/body bytes. |

## Functions

### `ObjectType::as_str` — Get the stored type word

**Core idea:** Keep header spelling consistent.

| | Details |
| --- | --- |
| **Input → output** | &ObjectType → static string. |
| **Steps** | Match variant to blob, tree, commit, or tag. |
| **Called by** | hash_object and write_object. |
| **Key behavior** | No allocation or I/O. |

### `ObjectType::from_str` — Parse a stored type word

**Core idea:** Reject bodies with unknown type labels.

| | Details |
| --- | --- |
| **Input → output** | &str → Result<ObjectType, String>. |
| **Steps** | Match the four lowercase type words; error otherwise. |
| **Called by** | read_object through parse(). |
| **Key behavior** | Case-sensitive; a FromStr trait method. |

### `object_path` — Locate a loose object

**Core idea:** Split the ID into its directory prefix and filename.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + hexadecimal ID → Result<PathBuf, String>. |
| **Steps** | Require length 40 → split after two bytes → join prefix and remaining 38 bytes. |
| **Called by** | write_object and read_object. |
| **Key behavior** | Checks length only, not hexadecimal characters. Assumes ASCII IDs; a non-character-boundary split can panic for unsuitable Unicode input. |

### `hash_object` — Calculate an object ID

**Core idea:** Identify the uncompressed type/length header and body using the established format.

| | Details |
| --- | --- |
| **Input → output** | ObjectType + bytes → raw 20-byte ID. |
| **Steps** | Format type, byte length, and zero terminator → feed header and body to the sha1 library → return digest. |
| **Called by** | write_object; IndexEntry::matches_disk for content comparison. |
| **Key behavior** | Does not compress or write. The header is part of the ID, not only the content. |

### `write_object` — Save content as a loose object

**Core idea:** Reuse an existing ID instead of storing another copy.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + type + bytes → Result<[u8; 20], String>. |
| **Steps** | Calculate ID → derive object path → if absent create parent → zlib-compress header and body → finish stream → write file. |
| **Called by** | Add for blobs; tree writer; write_message_object for commits and tags. |
| **Key behavior** | Existing objects are trusted. Direct writes have no temporary-file rename or exclusive lock. Supports loose objects, not packfiles. |

### `read_object` — Decode and check the object envelope

**Core idea:** Restore bytes before letting callers interpret their format.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + ID → Result<(ObjectType, Vec<u8>), String>. |
| **Steps** | Read loose file → decompress → find zero separator → decode header → parse length → compare body length → parse type. |
| **Called by** | read_blob; read_commit; flatten_tree. |
| **Key behavior** | Checks envelope and body length, but does not recompute the requested ID. Missing files, decompression errors, malformed headers, and unsupported types return errors. |

### `read_blob` — Require file content

**Core idea:** Avoid treating a tree or commit body as working-file bytes.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + raw ID → Result<Vec<u8>, String>. |
| **Steps** | Hex-encode ID → read_object → require Blob → return body. |
| **Called by** | Diff; merge conflict-marker creation; worktree::write_blob. |
| **Key behavior** | Reads the whole blob into memory; does not write disk files. |

### `write_message_object` — Store header-and-message text

**Core idea:** Share commit and annotated-tag body assembly.

| | Details |
| --- | --- |
| **Input → output** | Objects directory + type + headers + message → Result<String, String>. |
| **Steps** | Trim trailing header newlines → add blank separator → append message → add final newline if needed → write_object → hex-encode ID. |
| **Called by** | Commit::write; tag command for annotated tags. |
| **Key behavior** | Accepts any ObjectType even though current callers use Commit or Tag. It does not validate header meanings. |

## Example workflow — storing a staged blob

```mermaid
flowchart LR
    S0["add reads file bytes"] --> S1
    S1["write_object calculates ID"] --> S2
    S2["Compress header and body"] --> S3
    S3["Save under two-level ID path"] --> S4
    S4["Return ID to index"]
```

**Storage layout:** an ID beginning `ab` is stored under `.pit/objects/ab/` with the remaining characters as its filename. Compression affects stored bytes, while the ID is calculated before compression.
