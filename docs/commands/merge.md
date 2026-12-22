# Merge — combine another branch with the current history

**Handler:** [`src/commands/merge.rs`](../../src/commands/merge.rs) · [Command guide](mod.md)

Merge first checks whether history already contains the requested branch or can advance directly to it. Diverged histories use a three-snapshot comparison and, when clean, a new two-parent commit.

## From the user's terminal

**Before running:** use an initialized repository with a current commit and an existing target branch. A new merge commit also needs an author identity.

```bash
pit merge feature
```

The argument is a local branch name. Output reports already-up-to-date history, a fast-forward, a new merge commit, or conflicting paths.

> [!WARNING]
> There is no complete merge-continuation state. The printed suggestion to fix conflicts and commit is not a two-parent continuation: add does not clear existing conflict stages, and ordinary commit does not read merge-parent metadata.

## Execution flow

```mermaid
flowchart LR
    S0["Read branch tips"] --> S1
    S1["Check ancestry"] --> S2
    S2["Fast-forward or compare three snapshots"] --> S3
    S3["Apply results"] --> S4
    S4["Save index and commit"] --> S5
    S5["Advance HEAD"]
```

## Functions and control flow

### `run(branch_name)` — choose the history path

The handler returns `Result<(), String>`. It resolves HEAD as ours, reads the named branch as theirs, and rejects an unborn current branch. Equal tips need no work. Otherwise `all_ancestors` determines whether theirs is already contained in ours, or whether ours is contained in theirs.

If ours is an ancestor of theirs, `checkout_commit` applies their existing snapshot and rebuilds the index. The handler then moves our selected reference to that commit and reports a fast-forward. It creates no commit in this path.

### Diverged histories — compare versions against a base

The same `run` function asks `find_merge_base` for a shared ancestor. An absent base becomes an empty map here. It loads base, ours, and theirs with `load_tree_map`, then passes all three maps to `merge_maps`.

That comparison selects changes made by one side and matching versions on both sides. Different edits to the same path become conflicts, even when the edited lines do not overlap. It returns data; the command performs the disk work.

### Conflicts — keep the available evidence

For each conflicted path, the handler creates index entries for the available base, ours, and theirs versions at stages 1, 2, and 3. If both sides have contents, it reads both blobs and writes them between HEAD and branch conflict markers.

It removes conflict paths from the current map passed to `apply_tree`, so application of clean results will not remove those marker files. It rebuilds the clean index, appends the conflict entries, saves it, prints each conflict, and returns an error without moving HEAD.

### Clean result — join both histories

With no conflicts, the handler writes the merged tree, resolves an identity, and stores a `Commit` whose parents are `[ours, theirs]`. It saves an index built from the resulting working files, advances HEAD's reference, and prints the short ID. This ordering means disk changes precede the new commit and reference update.

## How core modules take part

**[refs](../core/refs.md)** — Resolves HEAD, reads the other branch, and publishes a successful result.

**[graph](../core/graph.md)** — Checks all-parent ancestry and finds the first shared ancestor from its search.

**[checkout](../core/checkout.md)** — Handles the fast-forward file/index transition; uses index and worktree internally.

**[tree](../core/tree.md)** — Loads the three snapshots and writes the clean merged root.

**[merge](../core/merge.md)** — `merge_maps` returns resolved versions and conflicts without I/O.

**[index](../core/index.md)** — Builds normal and conflict-stage entries and saves the result.

**[objects](../core/objects.md)** — Reads conflict blobs and indirectly stores trees and commits.

**[fs](../core/fs.md)** — Writes marker bytes with the chosen file mode.

**[worktree](../core/worktree.md)** — Applies clean merged paths.

**[identity](../core/identity.md)** — Builds the merge author and committer, consulting config when needed.

**[commit](../core/commit.md)** — Writes the two-parent history record; graph/tree also read commit records.

## Data carried through the command

`HashSet<String>` supports ancestor checks. Three `TreeMap` values hold base/ours/theirs; `MergeResult` separates clean entries from conflicts. `Vec<IndexEntry>` carries the nonzero stages until the merged index is saved. Marker content is assembled as bytes so both versions can be included.

## Repository changes and output

Already-up-to-date results are read-only. Fast-forward updates files, index, and the selected reference. A clean diverged merge also stores trees and a two-parent commit. Conflicts can update files and the index while leaving HEAD at the old commit.

## When the command cannot finish

Missing branches, unborn HEAD, unreadable history, and write failures stop the command. Conflicts print path messages plus the returned automatic-merge error. There is no transaction: later failures can leave changed files, a changed index, or unreferenced objects. The diverged path does not run checkout preflight checks before its marker writes and clean application.
