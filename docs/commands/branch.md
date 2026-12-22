# Branch — manage names for history tips

**Handler:** [`src/commands/branch.rs`](../../src/commands/branch.rs) · [Command guide](mod.md)

A branch is a reference file containing a commit ID. This command lists those names, creates another pointer at HEAD, or removes an inactive pointer.

## From the user's terminal

**Before running:** use an initialized repository. Creating a branch requires a current commit.

```bash
pit branch
pit branch feature
pit branch -d feature
```

With no name, list branches. A name creates a branch without switching to it. `-d` / `--delete` removes the named branch.

> [!IMPORTANT]
> Deletion does not check whether the branch has been merged. It removes the name, not the commit objects.

## Execution flow

```mermaid
flowchart LR
    S0["Select list, create, or delete"] --> S1
    S1["Resolve HEAD as needed"] --> S2
    S2["Read or update branch refs"] --> S3
    S3["Print listing or deletion"]
```

## Functions and control flow

### `run(name, delete)` — choose one reference operation

`main` supplies an optional borrowed name and a deletion flag. The function returns `Result<(), String>` and takes the deletion path first. It requires a name, calls `delete_branch`, prints confirmation, and returns immediately.

If a name is present without deletion, the handler resolves HEAD and requires a commit ID. `create_branch` checks the name, rejects an existing branch file, and writes the new pointer. Successful creation is silent.

Without a name, the handler resolves the symbolic HEAD name and strips `refs/heads/` to identify the current local branch. `list_branches` recursively collects sorted names. The handler prints `*` beside the selected branch and two spaces before other names. Green highlighting is enabled only when stdout is a terminal.

Creating a branch does not ask checkout to do anything: both branches initially name the same saved snapshot.

## How core modules take part

**[refs](../core/refs.md)** — Provides `resolve_head`, `create_branch`, `delete_branch`, and `list_branches`. Listing also uses its recursive loose-reference walker.

## Data carried through the command

`Option<&str>` distinguishes listing from a named operation. The resolved reference identifies the selected branch; `Vec<String>` holds sorted names. Terminal detection affects display only, not stored values.

## Repository changes and output

Creation writes `.pit/refs/heads/<name>`; deletion removes that file. Listing is read-only. No operation here changes HEAD, the index, or working files.

## When the command cannot finish

Deletion without a name, deletion of the checked-out branch, a missing branch, an invalid creation name, or an existing destination produces an error. Creation before the first commit also fails. Filesystem failures propagate through `main`.
