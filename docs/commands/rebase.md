# Rebase — replay changes onto another branch

**Handler:** [`src/commands/rebase.rs`](../../src/commands/rebase.rs) · [Command guide](mod.md)

Rebase builds a replacement first-parent history on top of a local branch. Original author and message fields are reused; parent IDs and committer identities are written for the new history.

## From the user's terminal

**Before running:** use an initialized repository with a current commit and an existing destination branch. Replaying commits needs a configured identity.

```bash
pit rebase main
```

The destination is a branch name. The command reports no work, a fast-forward, or the count of replayed commits.

> [!IMPORTANT]
> There are no --continue or --abort modes. Replay follows first parents and writes one-parent commits; it does not preserve merge topology.

## Execution flow

```mermaid
flowchart LR
    S0["Resolve tips and ancestry"] --> S1
    S1["Find shared base"] --> S2
    S2["Collect oldest-first commits"] --> S3
    S3["Replay snapshots"] --> S4
    S4["Check out final result"] --> S5
    S5["Update current reference"]
```

## Functions and control flow

### `run(onto_branch)` — handle ancestry before replay

The handler returns `Result<(), String>`. After resolving ours and the destination tip, it returns up-to-date when the tips match or the destination is already in our history. If our tip is in the destination's history, it uses checkout and a reference update to fast-forward directly.

Diverged histories need a shared ancestor. `find_merge_base` supplies one, and `collect_commits_since` collects first-parent commits from our tip toward that base, reversing the list for oldest-first replay.

### Replaying one commit — transplant its snapshot change

For each original ID, `read_commit` recovers its metadata. The handler loads three maps: the original commit's first parent as base, the current replacement parent as ours, and the original commit as theirs. `merge_maps` uses the base to decide which changes can be transferred.

Any conflict immediately returns an error containing the original short ID and paths. For a clean result, the handler writes a new tree and a one-parent commit. Its author and message come from the original record; its committer comes from `current_identity`. The new ID becomes `current_parent` for the next replay.

### Publishing — apply only the final snapshot

Replay stores objects without changing working files or HEAD. After every replay succeeds, `checkout_commit` checks selected local-change cases, applies the final snapshot, and rebuilds the index. `update_head_ref` then advances the current branch or detached HEAD. The named destination branch is not moved.

## How core modules take part

**[refs](../core/refs.md)** — Reads both positions and updates the current pointer at completion.

**[graph](../core/graph.md)** — Performs ancestry checks, shared-base search, and first-parent replay collection.

**[commit](../core/commit.md)** — Reads original records and writes replacements.

**[tree](../core/tree.md)** — Loads replay snapshots and stores resulting trees; uses objects internally.

**[merge](../core/merge.md)** — Chooses file versions for each replay; does not merge different file contents line by line.

**[identity](../core/identity.md)** — Supplies current committer information through environment/config lookup.

**[checkout](../core/checkout.md)** — Applies the final snapshot using index, worktree, fs, and object helpers.

## Data carried through the command

`to_replay: Vec<String>` fixes replay order. `current_parent` starts at the destination ID and advances after every replacement commit. The three `TreeMap` values give `merge_maps` its inputs. `MergeResult.conflicts` is checked before saving each replacement.

## Repository changes and output

Can store replacement tree and commit objects. Working files, index, and the current reference change only at final checkout/publication, or during fast-forward. Success names the destination and replay count.

## When the command cannot finish

Unborn HEAD, a missing branch, no common ancestor, conflicts, and I/O errors return through `main`. A replay conflict does not write markers or conflict index entries. Earlier replacement objects may remain unreferenced. Failure during final checkout can partially change disk state; failure after checkout can leave the old reference with the new files/index.
