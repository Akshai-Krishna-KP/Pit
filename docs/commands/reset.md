# Reset — move history and choose which files follow

**Handler:** [`src/commands/reset.rs`](../../src/commands/reset.rs) · [Command guide](mod.md)

Reset changes the current reference to a selected commit. Its mode decides whether staging and working files are replaced as well.

## From the user's terminal

**Before running:** use an initialized repository and a resolvable target commit. HEAD and HEAD~N require a current commit.

```bash
pit reset --soft HEAD~1
pit reset --mixed HEAD
pit reset --hard main
```

The default target is HEAD and the default mode is mixed. The CLI rejects combinations of --soft, --mixed, and --hard.

> [!WARNING]
> Hard reset discards local contents at affected paths and has no checkout preflight protection. Back up changes you need before using it.

## Execution flow

```mermaid
flowchart LR
    S0["Choose mode"] --> S1
    S1["Resolve target"] --> S2
    S2["Move current reference"] --> S3
    S3["Replace index if mixed"] --> S4
    S4["Replace files and index if hard"]
```

## Functions and control flow

### `resolve_target(repo, target, head_commit)` — interpret the revision

Called only by `run`, this helper returns `Result<String, String>`. HEAD returns the supplied current ID. HEAD~N parses N as a nonnegative count, reads each commit, and follows its first parent that many times. Reaching a root too early is an error.

Other inputs first try `read_branch`. If branch reading fails, the helper tries `read_commit` using the supplied text as an object ID. This fallback validates a raw commit but can also replace a branch-read error with an object-read error. Tags and abbreviated IDs are not resolved.

### `run(target, soft, hard)` — apply the selected reach

`main` passes target plus two booleans; --mixed is represented by both booleans being false. `ResetMode` gives those choices explicit Soft, Mixed, and Hard variants.

After resolution, the handler immediately calls `update_head_ref`. Soft mode then prints its summary and returns. Staged and working changes remain in place.

For mixed mode, it loads the target snapshot, builds `Index::from_tree`, and saves it. Entries have empty stat caches because working files were not read or replaced.

Hard mode also loads the old committed snapshot. `apply_tree` receives overwrite=true so target files are written even when their committed entries have not changed. The handler then uses `Index::from_worktree` to save the target IDs with resulting disk metadata.

## How core modules take part

**[refs](../core/refs.md)** — Resolves HEAD, reads branch targets, and moves the current reference.

**[commit](../core/commit.md)** — Resolves raw commit IDs and first-parent HEAD~N steps.

**[tree](../core/tree.md)** — Loads target and, for hard mode, old snapshots; depends on commit/object reads.

**[index](../core/index.md)** — Builds and saves the mixed or hard result.

**[worktree](../core/worktree.md)** — Hard mode applies file deletions and writes through fs and objects.

## Data carried through the command

| Mode | Current reference | Index | Working files |
| --- | --- | --- | --- |
| Soft | Target ID | Kept | Kept |
| Mixed | Target ID | Target snapshot | Kept |
| Hard | Target ID | Target snapshot with disk metadata | Target files rewritten |

`ResetMode` makes the three branches explicit. Optional old HEAD and `TreeMap` snapshots supply the file transition; the new reference is written before those maps are loaded.

## Repository changes and output

Prints `HEAD is now at <short ID>`, with a soft/mixed suffix for those modes. No new commit is created. Hard reset removes old committed paths absent from the target and overwrites target paths; unrelated untracked paths are not a general cleanup target.

## When the command cannot finish

Bad revisions, walking beyond the root, unreadable objects, and write errors return through `main`. Since the reference moves first, an error loading the tree or applying files can leave HEAD already changed. No rollback or reflog recovery is implemented here.
