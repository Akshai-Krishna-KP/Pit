# Start — create an empty repository layout

**Handler:** [`src/commands/start.rs`](../../src/commands/start.rs) · [Command guide](mod.md)

Start makes the .pit directory and the starting symbolic HEAD. It prepares storage locations; no file snapshot or commit exists yet.

## From the user's terminal

**Before running:** choose the directory that should contain the repository. An existing .pit path causes an early return.

```bash
pit start
```

On creation it prints `Initialized empty pit repository in .pit/`. An existing .pit prints the existing-repository message and returns success.

> [!NOTE]
> Initialization does not create an index, configuration file, branch-tip file, or initial commit.

## Execution flow

```mermaid
flowchart LR
    S0["Check .pit existence"] --> S1
    S1["Create object and reference folders"] --> S2
    S2["Write symbolic HEAD"] --> S3
    S3["Print initialization result"]
```

## Functions and control flow

### `run()` — prepare storage and an unborn branch

This argument-free handler returns `Result<(), String>`. It checks `.pit` with exists(); if any path already occupies that name, it prints a message and returns without verifying or repairing its layout.

For a new repository it creates objects, refs/heads, refs/tags, and refs/remotes with `create_dir_all`. It then writes `ref: refs/heads/main` and a newline to HEAD.

The main branch file is deliberately absent at this point because there is no commit ID to put into it. Core reference resolution handles that as an unborn branch. The first commit later creates the branch pointer through its reference update.

Start is the only CLI command exempt from main's existing-.pit-directory guard. It does not need identity configuration and does not inspect or stage working files.

## How core modules take part

This handler uses the Rust standard library directly. It creates the initial layout that the core modules will use later.

## Data carried through the command

`root_dir: &Path` supplies the metadata root. There are no custom data structures or snapshot collections in this handler; creation order is represented directly by the filesystem calls.

## Repository changes and output

```text
.pit/
├── HEAD                 ref: refs/heads/main
├── objects/
└── refs/
    ├── heads/
    ├── tags/
    └── remotes/
```

Later, objects stores blobs/trees/commits/tags; refs manages names; index creates `.pit/index` when staging is saved. The remotes directory alone does not implement remote commands.

## When the command cannot finish

Directory creation and HEAD-writing failures return through `main`. The handler does not undo folders already created. A retry sees the existing .pit path and returns early rather than completing a partially initialized layout.
