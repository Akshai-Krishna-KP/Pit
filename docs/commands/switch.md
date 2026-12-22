# Switch — select a branch or detached commit

**Handler:** [`src/commands/switch.rs`](../../src/commands/switch.rs) · [Command guide](mod.md)

Switch changes what HEAD follows. Existing destinations also require checking out their snapshot, while a new branch starts at the current commit without replacing files.

## From the user's terminal

**Before running:** use an initialized repository. New branches require a current commit; existing destinations must resolve to a branch or, with --detach, a full commit ID.

```bash
pit switch feature
pit switch -c experiment
pit switch --detach <full-commit-id>
```

`-c` / `--create` creates and selects a branch. --detach selects an explicit commit. The CLI rejects combining create and detach.

> [!IMPORTANT]
> Detached switching accepts a commit object ID, not a general revision expression or tag name. Checkout checks happen before changing HEAD, but file/index writes are not rolled back on failure.

## Execution flow

```mermaid
flowchart LR
    S0["Resolve current HEAD"] --> S1
    S1["Choose create, branch, or detach"] --> S2
    S2["Check out destination if needed"] --> S3
    S3["Write HEAD"] --> S4
    S4["Print result"]
```

## Functions and control flow

### `run(target, create, detach)` — route three forms of switching

The handler returns `Result<(), String>` and resolves the current reference and optional commit first. Creation is handled before other modes. It requires the current ID, calls `create_branch`, writes a symbolic HEAD pointing to the new branch, and prints confirmation. Working files and the index remain as they were.

Detached mode validates the target using `read_commit`, then calls `checkout_commit`. Only after checkout succeeds does `update_head_ref` write the target ID directly to HEAD. No branch tip is advanced. The current implementation's summary says `HEAD is not at <short ID>`; despite that wording, HEAD has been written to the supplied ID.

For ordinary branch switching, the handler returns early if symbolic HEAD already names that branch. Otherwise `read_branch` obtains its commit, checkout applies it, and `write_ref` makes HEAD symbolic to that branch. The target branch pointer itself is unchanged.

### What checkout contributes

Checkout loads old and target snapshots and the normal index. It checks selected affected paths for staged/working edits and target paths for untracked collisions, then delegates file application and rebuilds the index. These checks cover specific cases; they are not a complete guarantee that every kind of staged change is preserved.

## How core modules take part

**[refs](../core/refs.md)** — Reads current/destination positions, creates branches, and writes symbolic or detached HEAD.

**[commit](../core/commit.md)** — Validates the explicit detached destination; tree loading also reads commit records.

**[checkout](../core/checkout.md)** — Coordinates the snapshot transition with tree, index, and worktree.

**[tree](../core/tree.md)** — Indirectly loads destination and current snapshots.

**[index](../core/index.md)** — Indirectly checks normal entries and saves the checked-out staging state.

**[worktree](../core/worktree.md)** — Indirectly applies contents through fs and objects.

## Data carried through the command

`target: &str` names a branch or explicit ID according to the mode. Optional current reference and ID distinguish attached, detached, and unborn states. Two booleans select the mode; the CLI prevents their conflicting combination.

## Repository changes and output

Creation writes a branch ref and symbolic HEAD. Existing branch/detached switching can replace working files and the index, then rewrites HEAD. Re-selecting the current branch only prints its already-on message.

## When the command cannot finish

Missing destinations, an invalid detached object, unborn creation, and checkout refusals return through `main`. Checkout or later HEAD-write failures can leave partial changes. In create mode, a successful branch creation followed by a failed HEAD write leaves the branch present without selecting it.
