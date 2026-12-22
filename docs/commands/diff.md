# Diff — inspect content changes before committing

**Handler:** [`src/commands/diff.rs`](../../src/commands/diff.rs) · [Command guide](mod.md)

Diff chooses two versions of each file and prints their line differences. Snapshot selection uses core modules; the line comparison and presentation functions live in this command file.

## From the user's terminal

**Before running:** use an initialized repository. Ordinary diff inspects indexed files; staged diff can compare a first staged snapshot against an empty HEAD.

```bash
pit diff
pit diff --staged
```

Ordinary diff compares staged content with disk. `--staged` compares HEAD with staging. Changes are printed with file headers and space, minus, or plus line prefixes; no differences produce no output.

> [!NOTE]
> Untracked files and conflict-only entries are omitted. Line splitting also means a final-newline-only change can produce headers without a distinct changed line.

## Execution flow

```mermaid
flowchart LR
    S0["Choose comparison sides"] --> S1
    S1["Load normal index entries"] --> S2
    S2["Find differing contents"] --> S3
    S3["Compare lines"] --> S4
    S4["Print changes"]
```

## Functions and control flow

### `run(staged)` — choose the old and new contents

`main` passes the flag; the handler returns `Result<(), String>`. It detects terminal output for coloring, loads the index, and borrows a sorted stage-zero view.

For staged output, it resolves HEAD and loads its tree. A union of committed and indexed paths includes additions and deletions. Equal blob IDs are skipped; otherwise each available blob is read, with an empty byte vector standing in for an absent side.

For ordinary output, it visits indexed paths only. An existing file whose cached details or content match the index is skipped. Otherwise it reads the staged blob and the disk bytes, using empty bytes if the disk path is missing. Both modes pass their byte pairs to `print_file_diff`.

### `print_file_diff(path, old_bytes, new_bytes, use_color)` — present one file

This helper is called only by `run` and returns `()`. It immediately skips equal byte arrays, then prints the file headers. If either side contains a zero byte, it reports a binary difference and stops for that file.

Text bytes are decoded with replacement for invalid UTF-8, split into lines, and passed to `diff_lines`. Context lines begin with a space; removals use minus and additions use plus. Terminal output adds red/green colors. It prints the whole line sequence rather than grouped, numbered hunks.

### `diff_lines(old, new)` — find a shared line sequence

The helper borrows line slices and returns `Vec<DiffLine>`. It fills a longest-common-subsequence table from the ends of the inputs: equal lines extend a match, while unequal lines keep the better remaining score.

A forward walk then emits unchanged lines for equal pairs. On a mismatch it chooses the removal or addition that preserves more matches, preferring removal on a tie. Once one side ends, the rest are removals or additions. The table needs memory proportional to the product of the two line counts.

`DiffLine` has Context, Remove, and Add variants, each borrowing its line. This keeps comparison separate from terminal formatting without copying line text.

## How core modules take part

**[index](../core/index.md)** — `load`, `stage_zero`, and `matches_disk` select staged versions and skip unchanged disk files.

**[refs](../core/refs.md)** — Staged mode resolves HEAD before selecting its committed tree.

**[tree](../core/tree.md)** — `load_tree_map` provides committed paths and blob IDs; indirectly reads commit and object records.

**[objects](../core/objects.md)** — `read_blob` supplies stored file bytes.

## Data carried through the command

| Value | Role |
| --- | --- |
| `BTreeSet<&str>` | Union of staged/committed paths in stable order. |
| `Vec<u8>` | Old and new content, including empty placeholders for absent files. |
| `Vec<Vec<usize>>` | Scores for longest matching line sequences. |
| `DiffLine<'a>` | Borrowed context, removal, or addition for display. |

The comparison ultimately prints content changes. Mode-only changes can pass metadata checks yet produce no file output when the bytes match.

## Repository changes and output

Reads index, stored objects, and working files. It writes no repository state. A found difference still returns success; this command does not implement a separate difference exit code.

## When the command cannot finish

Index errors, invalid HEAD, missing objects, decompression errors, and unreadable working files propagate to the common CLI error path. Some earlier files may already have been printed when a later file fails.
