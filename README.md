# Pit

Pit is an educational Git replica written in Rust. It implements local version control with a staging index, commits, branches, tags, merging, and rebasing. Repository data is stored in `.pit/`.

## Installation

Building from source requires a Unix-like system, a recent stable Rust toolchain with Cargo, Git, and a C compiler/linker. Windows users can build and run Pit through WSL; native Windows builds are unsupported.

### Build from source

```sh
git clone https://github.com/Akshai-Krishna-KP/Pit.git
cd Pit
cargo build --release --locked
./target/release/Pit --help
```

The release executable is generated at `target/release/Pit`.

### Install locally

Install the executable as `pit` in `~/.local/bin`:

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/Pit "$HOME/.local/bin/pit"
export PATH="$HOME/.local/bin:$PATH"
pit --help
```

For persistent access, add `~/.local/bin` to `PATH` in the shell configuration.

Compiled binaries are specific to their target operating system and CPU architecture. Rust and Cargo are required only for building from source.

## Quick start

Run repository commands from the directory containing `.pit/`.

```sh
mkdir example
cd example
pit start
pit config user.name "Alex Morgan"
pit config user.email "alex@example.com"
printf 'Hello, Pit!\n' > notes.txt
pit add notes.txt
pit status
pit commit -m "Initial commit"
pit log
```

Configuration is stored in `.pit/config`. Use `pit config --global` to read or write `~/.pitconfig`; the current CLI requires an initialized repository even for global configuration. `PIT_AUTHOR_NAME` and `PIT_AUTHOR_EMAIL` override configured author values.

## Git interoperability

Pit and Git can read each other’s commits and staged files within the supported repository format. Regular-file smoke checks covering all 15 commands passed with Git 2.56.1, including a clean two-parent merge, rebase, and reading Git-created commits and staged entries. This does not imply complete Git command parity.

From an initialized Pit repository, Git can inspect the same data with its [`GIT_DIR`](https://git-scm.com/docs/git) override:

```sh
mkdir -p .pit/info
printf '.pit/\n' >> .pit/info/exclude
GIT_DIR=.pit git status
GIT_DIR=.pit git log --oneline
```

The exclusion prevents Git from treating `.pit/` itself as working files. Run these commands from the repository root. Compatibility covers SHA-1 repositories with loose objects, loose references, and a version-2 index; packed objects/references and index version 4 are unsupported. Avoid Git garbage collection, repacking, or reference packing on repositories still used by Pit.

## Commands

| Command | Purpose |
| --- | --- |
| `start` | Initialize a repository. |
| `add <files...>` | Stage files or directory contents. |
| `commit -m <message>` | Commit staged changes. |
| `status` | Show staged, unstaged, and untracked files. |
| `diff [--staged]` | Compare working files with the index, or the index with HEAD. |
| `log` | Show commit history along first-parent links. |
| `rm [--cached] <files...>` | Remove tracked files, or only their index entries. |
| `branch [name]` | List or create branches; use `-d <name>` to delete one. |
| `switch <branch>` | Switch branches; use `-c` to create one or `--detach` with a commit hash. |
| `restore [--staged] <files...>` | Restore working files or unstage changes. |
| `merge <branch>` | Merge another local branch. |
| `rebase <branch>` | Replay local commits onto another branch. |
| `reset [--soft\|--mixed\|--hard] [target]` | Move HEAD and optionally reset the index and working files. |
| `tag [name]` | List or create tags; use `-a -m` for annotated tags or `-d` to delete. |
| `config [--global] <key> [value]` | Read or write configuration. |

Use `pit <command> --help` for arguments and options.

A `.pitignore` file in the repository root excludes matching paths during directory traversal. Explicitly named files can still be staged.

## Performance

The recorded benchmark below was measured on 2026-12-22 with a release build of Pit and Git 2.56.1 on Linux, an Intel Core i7-13650HX, and a Btrfs filesystem. It is a snapshot of that run, not a performance guarantee for later revisions.

The workload contains **20,000 text files across 200 folders** (78.125 MiB), with one-byte edits to **4,000 files**. The chart and table show median elapsed time and peak resident memory from five measured trials after warmup, with filesystem caches retained.

![Measured Pit and Git elapsed time and peak memory](docs/performance.svg)

| Operation | Pit time (ms) | Git time (ms) | Pit peak RSS (MiB) | Git peak RSS (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Stage 20,000 files | 3,442.4 | 1,129.9 | 9.68 | 8.82 |
| Commit 20,000 files | 33.0 | 215.3 | 10.70 | 16.61 |
| Status: clean | 105.2 | 9.2 | 12.67 | 8.55 |
| Status: 4,000 modified | 119.0 | 53.6 | 12.77 | 10.20 |
| Diff: 4,000 modified | 276.2 | 190.8 | 7.63 | 40.33 |
| Restage directory | 1,082.2 | 299.1 | 9.66 | 9.34 |
| Commit 4,000 changes | 31.9 | 166.0 | 10.71 | 9.48 |
| Switch to baseline | 273.1 | 219.4 | 17.75 | 10.61 |
| Switch to updated | 271.2 | 239.4 | 17.89 | 10.70 |

Results depend on the workload and machine. The benchmark can be rerun with `python3 scripts/benchmark.py`; results are saved under `target/pit-benchmark/`.

### Likely causes

These are explanations based on the implementation, not confirmed by CPU or allocation profiling.

| Observation | Likely contributing factors |
| --- | --- |
| Slower staging and restaging | Pit reads and hashes every selected file, including unchanged files. Each index update searches a vector, making whole-directory lookup work quadratic in the number of files. Restaging avoids rewriting existing objects but still performs those reads and searches. |
| Faster commits | Pit builds commits directly from the staged index without refreshing working-file metadata or generating Git's detailed commit summary. The commands perform different amounts of work. |
| Slower status and higher memory use | Pit reconstructs the HEAD tree, traverses the working directory, maintains several path collections, and checks file metadata sequentially. |
| Slower diff but lower memory use | Pit computes a quadratic line-diff table and formats all context lines. Processing one 64-line file at a time keeps temporary allocations small for this workload. The cause of Git's higher memory peak was not isolated. |
| Slower switching and higher memory use | Pit holds both flattened trees and index views, then rebuilds metadata for all 20,000 index entries even though only 4,000 files change. |

## Project scope

Pit is intended for learning and experimentation with local version control. Remote operations and merge/rebase continuation or abort are not implemented. Merge compares whole-file versions; different edits to the same file can conflict even when they affect separate lines. Rebase follows first-parent history rather than preserving merge topology.

> [!IMPORTANT]
> Conflict recovery is incomplete: staging a resolved file does not clear existing conflict stages, and ordinary commit does not record a pending merge's second parent. Working-file writes also do not reconstruct symbolic links.

> [!WARNING]
> File, index, and reference updates are not transactional, and local-change protection is incomplete. Keep backups of valuable work when experimenting with commands that replace or remove files.

## Documentation and contributing

- [Project architecture and workflow](docs/README.md) — entry points, storage, and dependency diagrams.
- [Command guides](docs/commands/mod.md) — usage, execution flow, core interactions, and failure behavior.
- [Core module guides](docs/core/mod.md) — functions, data structures, and module relationships.
- [Contributing](CONTRIBUTING.md) — required coding style, module boundaries, and verification steps.

## License

Released under the [Unlicense](LICENSE), permitting use, modification, sale, and redistribution without an attribution requirement. Third-party dependencies retain their own licenses.
