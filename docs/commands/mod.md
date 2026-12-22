# Commands — from terminal input to repository changes

**Source:** [`src/commands/mod.rs`](../../src/commands/mod.rs) · [Core module guide](../core/mod.md)

Each command guide follows the operation from the user's arguments through its handler and the shared core functions. Examples assume the executable is available as `pit`; they focus on the command being explained.

## Command guides

| Command | Purpose |
| --- | --- |
| [add](add.md) | Select working-file versions for staging. |
| [branch](branch.md) | List, create, or remove branch pointers. |
| [commit](commit.md) | Record the staged snapshot in history. |
| [config](config.md) | Read and write local/global settings. |
| [diff](diff.md) | Show content changes between two states. |
| [log](log.md) | Display first-parent commit history. |
| [merge](merge.md) | Combine branch snapshots and histories. |
| [rebase](rebase.md) | Replay first-parent changes onto another branch. |
| [reset](reset.md) | Move the current reference and optionally replace files. |
| [restore](restore.md) | Restore working files or staged entries. |
| [rm](rm.md) | Remove staged entries and optionally disk files. |
| [start](start.md) | Create repository folders and symbolic HEAD. |
| [status](status.md) | Compare committed, staged, and disk state. |
| [switch](switch.md) | Select a branch or detached commit. |
| [tag](tag.md) | List, create, or delete commit labels. |

## The common entry path

```mermaid
flowchart LR
    User["Terminal arguments"] --> Clap["main.rs: parse arguments"]
    Clap --> Guard["Require .pit except for start"]
    Guard --> Handler["commands/name.rs: run"]
    Handler --> Core["Shared core operations"]
    Handler --> Output["Output or returned error"]
    Output --> Main["main prints errors and exits 1"]
```

Clap defines accepted arguments and rejects missing required values or conflicting flags before a handler runs. Main then checks for a `.pit` directory in the current directory; it does not search parent directories. This guard also applies to `config --global`.

Handlers return `Result<(), String>`. An error reaches main, which prints `Error: ...` to stderr and exits with code 1. Successful handlers finish normally; read-only commands such as diff do not use a special exit code to signal differences. Clap's argument errors use its own reporting path.

## What mod.rs does

This file contains only `pub mod` declarations. It defines no functions or data structures. Those declarations expose each command handler to main through the library's commands module.

Handlers do not call one another. They select the operation, arrange calls to core, and print the result. Core modules supply reusable index, object, tree, reference, history, and filesystem behavior. `RepoPaths` in [`src/lib.rs`](../../src/lib.rs) supplies repository paths to most handlers; start builds its initial paths directly.

> [!IMPORTANT]
> The guides describe the current implementation, including partial-write behavior and incomplete conflict continuation. Familiar Git command names do not imply that every Git option or safety check exists here.
