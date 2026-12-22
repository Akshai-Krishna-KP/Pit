# Tag — give a saved commit a stable name

**Handler:** [`src/commands/tag.rs`](../../src/commands/tag.rs) · [Command guide](mod.md)

Tag names the current commit without switching to it. A lightweight tag stores that commit ID directly; an annotated tag stores an extra object containing a message and tagger identity.

## From the user's terminal

**Before running:** use an initialized repository. Creating a tag needs a current commit; annotations also need a configured identity.

```bash
pit tag
pit tag v1.0
pit tag -a v1.1 -m "First release"
pit tag -d v1.0
```

With no name, list tags. A bare name creates a lightweight tag. `-a` / `--annotate` requires a message; supplying `-m` / `--message` also selects annotation without -a. `-d` / `--delete` removes a name.

> [!NOTE]
> Deleting a tag removes its name, not its target objects. Creation always targets the current commit; there is no separate target-revision argument.

## Execution flow

```mermaid
flowchart LR
    S0["Choose list, delete, or create"] --> S1
    S1["Resolve current commit for creation"] --> S2
    S2["Write annotation if requested"] --> S3
    S3["Write tag reference"]
```

## Functions and control flow

### `run(name, annotate, message, delete)` — select the tag operation

The handler returns `Result<(), String>`. Deletion has priority: require a name, check its file below refs/tags, remove it, print confirmation, and return. The CLI prevents deletion from being combined with annotation or message flags.

Without deletion and without a name, `list_refs` returns sorted tag names. The handler prints them and exits; this path does not require any commit or identity. Annotation flags alone do not change that name-less listing path.

### Creating — choose a reference target

For a named creation, the handler resolves HEAD, requires a current commit, and rejects an existing tag path. The default target is the current commit ID.

If annotate is true or a message is present, it requires the message and gets `current_identity`. It formats object, type, tag, and tagger headers, then calls `write_message_object` with `ObjectType::Tag`. The returned tag object ID replaces the commit ID as the reference target.

Finally, `write_ref` writes refs/tags/name with that chosen target. Creation is silent. The annotated record points to the commit; the reference points to the annotated record. That extra level is why the two tag types have different IDs.

## How core modules take part

**[refs](../core/refs.md)** — Lists names, resolves HEAD, and writes the tag reference. Deletion uses std::fs directly.

**[identity](../core/identity.md)** — Creates annotation tagger text, consulting config when environment values are absent.

**[objects](../core/objects.md)** — `write_message_object` stores the annotation with a separator, final newline, and loose-object envelope.

## Data carried through the command

| Value | Role |
| --- | --- |
| Optional name/message | Choose listing or named creation and supply annotation text. |
| `commit_hex` | Current commit selected by HEAD. |
| Annotation headers | Point the tag object to that commit and record the tagger. |
| `target_hex` | Commit ID for lightweight tags, tag object ID for annotated tags. |

The branch and HEAD are only read to select the current commit; creating a tag does not move either.

## Repository changes and output

Listing is read-only. Creation writes a tag reference and may add an annotated tag object. Deletion removes the reference only. Index and working contents are unchanged.

## When the command cannot finish

Missing deletion names, nonexistent tags, duplicate creation names, unborn HEAD, missing annotation messages, missing identity, and write failures return through `main`. An annotation can remain unreferenced if its later reference write fails. Tag paths are joined directly; this handler does not apply the branch-name validator.
