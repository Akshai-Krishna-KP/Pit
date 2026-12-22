# Status — compare committed, staged, and working files

**Handler:** [`src/commands/status.rs`](../../src/commands/status.rs) · [Command guide](mod.md)

Status explains where each visible change sits: already staged, only on disk, or outside the normal index. It performs two comparisons instead of treating all file changes as one list.

## From the user's terminal

**Before running:** use an initialized repository. Status also works before the first commit.

```bash
pit status
```

Output starts with the branch or detached HEAD label, then prints only nonempty change groups. An empty set of groups produces the clean message.

> [!NOTE]
> Ignore rules filter the working-directory walk. They do not hide an indexed file from the tracked-file comparisons.

## Execution flow

```mermaid
flowchart LR
    S0["Load HEAD snapshot"] --> S1
    S1["Load stage-zero index"] --> S2
    S2["Collect working paths"] --> S3
    S3["Compare HEAD to index"] --> S4
    S4["Compare index to disk"] --> S5
    S5["Print groups"]
```

## Functions and control flow

### `run()` — compare three states without changing them

The handler returns `Result<(), String>`. `resolve_head` supplies the display position and optional commit. `load_tree_map` turns that commit into a flat snapshot; before a first commit it returns an empty map.

The index supplies a borrowed stage-zero view. Separately, `collect_files` walks the current directory and uses ignore rules to collect working files. Normalization converts their spelling into the strings used for comparison.

### Committed versus staged — what the next commit would change

For each normal index entry, absence from HEAD means a new file. A different mode or blob ID means modified. A second pass finds paths in HEAD but absent from the normal index, which are staged deletions. These results are sorted by path.

### Staged versus disk — what has not been staged

For every normal entry, a missing disk path is an unstaged deletion. Otherwise `matches_disk` checks cached size, mode, and modification time, falling back to reading and comparing content when needed. It can therefore skip content reads when the cache matches.

Untracked paths are the collected working paths absent from the normal index. These are independent of the first comparison: one file can appear as both staged and unstaged if it was edited again after add.

The handler prints its heading and groups only after collecting the results. The vectors hold display labels and borrowed paths; formatting does not change staging.

## How core modules take part

**[refs](../core/refs.md)** — Resolves the current position for the label and snapshot source.

**[tree](../core/tree.md)** — Loads HEAD paths, indirectly using commit and object reading.

**[index](../core/index.md)** — Supplies normal entries and disk comparison; its content fallback uses object hashing.

**[fs](../core/fs.md)** — Collects and normalizes working paths.

**[ignore](../core/ignore.md)** — Participates through fs traversal, filtering discovered untracked candidates.

## Data carried through the command

| Collection | Contents |
| --- | --- |
| `TreeMap` | Committed modes and blob IDs. |
| Stage-zero map | Borrowed normal staged entries. |
| `BTreeSet` values | Collected disk paths, then normalized strings. |
| Staged/unstaged vectors | Labels and paths for display. |

These collections distinguish “changed since commit” from “changed since staging.” A single changed flag could not express both.

## Repository changes and output

Prints branch/HEAD state and staged, unstaged, and untracked groups. No index refresh or repository write occurs. With no commit it also prints `No commits yet`.

## When the command cannot finish

Bad HEAD, unreadable index or trees, traversal failures, and metadata/content-read errors return through `main`. Nonzero index stages are excluded rather than reported as a dedicated conflict group; conflict-only paths can consequently appear deleted or untracked.
