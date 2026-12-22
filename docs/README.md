# Pit — architecture and workflow

Pit is a Rust command-line version-control project. It stages file versions, records snapshots, follows history, and manages branches using Git-style loose objects and reference files under `.pit`.

## Find the right guide

| If you want to understand… | Start here |
| --- | --- |
| Installation, usage, and measured performance | [Project README](../README.md) |
| A command from terminal input to repository changes | [Command guides](commands/mod.md) |
| A shared function, data structure, or storage format | [Core module guides](core/mod.md) |
| How the whole program fits together | This document. |

Each source file in `src/commands` and `src/core` has a corresponding guide, including both module declaration files.

## The three states Pit works with

A working file, its staged version, and its committed version can all differ. Keeping these separate explains most commands.

```mermaid
flowchart LR
    Working["Working tree: current disk files"] -->|"add: select file versions"| Index["Index: staged snapshot"]
    Index -->|"commit: write tree and record"| History["History: commits and stored trees"]
    History -->|"HEAD selects a commit"| Head["Committed snapshot"]
    Index -->|"restore"| Working
    Head -->|"restore --staged"| Index
    Head -. "status and staged diff compare" .-> Index
    Index -. "status and ordinary diff compare" .-> Working
```

The index contains paths, modes, blob IDs, and cached metadata—not file contents. A commit contains a root tree ID, parents, identities, and a message—not copies of every file. Trees connect directory names to saved versions; blobs contain file bytes.

## A complete working session

This example assumes `pit` is on PATH and runs in the intended repository directory.

```bash
pit start
pit config user.name "Alex"
pit config user.email "alex@example.com"
# Create or edit project files here.
pit add src
pit diff --staged
pit commit -m "Save initial source"
pit status
pit switch -c feature
# Edit files, then stage and commit again.
pit log
```

**Initialize:** [start](commands/start.md) creates storage folders and a symbolic HEAD naming main. Main has no tip until the first commit.

**Select versions:** [add](commands/add.md) walks selected paths through filesystem and ignore helpers, writes blobs, and saves index entries. Editing a file afterward leaves its staged version unchanged.

**Record history:** [commit](commands/commit.md) converts the index to a tree map, writes directory trees, resolves a parent and identity, stores a commit, and advances the selected reference. Objects are stored before their IDs are published through a branch or HEAD.

**Inspect:** [status](commands/status.md) compares committed, staged, and disk states. [diff](commands/diff.md) displays content differences. [log](commands/log.md) reads the first-parent chain.

**Change direction:** [switch](commands/switch.md) selects branches or detached commits. [merge](commands/merge.md) combines snapshots, while [rebase](commands/rebase.md) writes replacement first-parent history. [reset](commands/reset.md), [restore](commands/restore.md), and [rm](commands/rm.md) change different combinations of pointers, staging, and files; their guides explain the boundaries.

## main.rs — arguments, dispatch, and errors

[`src/main.rs`](../src/main.rs) is the binary entry point. `Cli` uses Clap's `Parser` derive; `Commands` uses `Subcommand`. Each enum variant defines one command's positional arguments and flags. Clap handles required arguments, defaults, and conflicting options before repository work begins.

`main()` then checks for a `.pit` directory, except for start. It matches the selected variant and passes its fields to the corresponding `commands::<name>::run` function. For reset, --mixed is represented by both soft and hard being false; the parsed mixed field is not passed separately.

Handlers return `Result<(), String>`. On error, main prints `Error: ...` to stderr and exits with code 1. Clap has its own argument-error path. A successful diff returns normally even when it prints changes.

> [!IMPORTANT]
> Commands use the current directory as the repository root. Main does not search parent directories. Its repository guard also applies to `config --global`.

## lib.rs — shared module exports and paths

[`src/lib.rs`](../src/lib.rs) is the library entry point. It exports `commands` and `core`, defines `PIT_DIR` as `.pit`, and supplies `RepoPaths`. The binary imports the library as `Pit::commands`; inside the library, `crate::` refers to this library root.

### RepoPaths::open() — use the current directory

`open()` calls `from_root(Path::new("."))`. Most handlers and checkout use the resulting path bundle rather than constructing every metadata location themselves. It does not discover a repository or test whether paths exist.

### RepoPaths::from_root(root) — build metadata locations

This function joins the supplied root with `.pit` and its standard children. It returns owned `PathBuf` values without creating or reading any files. Start creates its layout directly, and add currently builds its index path directly as `.pit/index`.

| Field | Location beneath the supplied root |
| --- | --- |
| `root` | Root itself. |
| `pit_dir` | `.pit` |
| `objects_dir` | `.pit/objects` |
| `refs_dir` | `.pit/refs` |
| `heads_dir` | `.pit/refs/heads` |
| `head_file` | `.pit/HEAD` |
| `index_file` | `.pit/index` |
| `config_file` | `.pit/config` |

`commands/mod.rs` and `core/mod.rs` expose their child files with `pub mod`. Those declarations organize modules; they do not run commands or initialize storage.

## Dependency map

The following views cover explicit source dependencies across all Rust files. Arrows point **from the file using a dependency to that dependency**. They include imports and fully qualified uses, not every individual function call. Standard prelude types such as String, Vec, Option, and Result are implicit and are not separate graph nodes. Cargo's transitive package graph is outside this source map.

### Project modules — crate:: and the binary's library import

Solid arrows represent implementation dependencies. Dashed arrows mark snapshot-type-only dependencies. Root declaration edges show which module groups the library exposes; main's command edges show dispatch through those exports.

```mermaid
flowchart LR
    Main["main.rs"] --> LibraryCommands["Pit::commands"]
    Lib["lib.rs"] --> LibraryCommands
    Lib --> LibraryCore["crate::core"]
    Paths["crate::RepoPaths — lib.rs"]
    subgraph Commands
        cmd_add["commands/add"]
        cmd_branch["commands/branch"]
        cmd_commit["commands/commit"]
        cmd_config["commands/config"]
        cmd_diff["commands/diff"]
        cmd_log["commands/log"]
        cmd_merge["commands/merge"]
        cmd_rebase["commands/rebase"]
        cmd_reset["commands/reset"]
        cmd_restore["commands/restore"]
        cmd_rm["commands/rm"]
        cmd_start["commands/start"]
        cmd_status["commands/status"]
        cmd_switch["commands/switch"]
        cmd_tag["commands/tag"]
    end
    subgraph Core
        core_checkout["core/checkout"]
        core_commit["core/commit"]
        core_config["core/config"]
        core_fs["core/fs"]
        core_graph["core/graph"]
        core_identity["core/identity"]
        core_ignore["core/ignore"]
        core_index["core/index"]
        core_merge["core/merge"]
        core_objects["core/objects"]
        core_refs["core/refs"]
        core_tree["core/tree"]
        core_worktree["core/worktree"]
    end
    LibraryCommands --> cmd_add
    LibraryCommands --> cmd_branch
    LibraryCommands --> cmd_commit
    LibraryCommands --> cmd_config
    LibraryCommands --> cmd_diff
    LibraryCommands --> cmd_log
    LibraryCommands --> cmd_merge
    LibraryCommands --> cmd_rebase
    LibraryCommands --> cmd_reset
    LibraryCommands --> cmd_restore
    LibraryCommands --> cmd_rm
    LibraryCommands --> cmd_start
    LibraryCommands --> cmd_status
    LibraryCommands --> cmd_switch
    LibraryCommands --> cmd_tag
    LibraryCore --> core_checkout
    LibraryCore --> core_commit
    LibraryCore --> core_config
    LibraryCore --> core_fs
    LibraryCore --> core_graph
    LibraryCore --> core_identity
    LibraryCore --> core_ignore
    LibraryCore --> core_index
    LibraryCore --> core_merge
    LibraryCore --> core_objects
    LibraryCore --> core_refs
    LibraryCore --> core_tree
    LibraryCore --> core_worktree
    cmd_add --> Paths
    cmd_add --> core_fs
    cmd_add --> core_index
    cmd_add --> core_objects
    cmd_branch --> Paths
    cmd_branch --> core_refs
    cmd_commit --> Paths
    cmd_commit --> core_commit
    cmd_commit --> core_identity
    cmd_commit --> core_index
    cmd_commit --> core_refs
    cmd_commit --> core_tree
    cmd_config --> Paths
    cmd_config --> core_config
    cmd_diff --> Paths
    cmd_diff --> core_index
    cmd_diff --> core_objects
    cmd_diff --> core_refs
    cmd_diff --> core_tree
    cmd_log --> Paths
    cmd_log --> core_commit
    cmd_log --> core_refs
    cmd_merge --> Paths
    cmd_merge --> core_checkout
    cmd_merge --> core_commit
    cmd_merge --> core_fs
    cmd_merge --> core_graph
    cmd_merge --> core_identity
    cmd_merge --> core_index
    cmd_merge --> core_merge
    cmd_merge --> core_objects
    cmd_merge --> core_refs
    cmd_merge --> core_tree
    cmd_merge --> core_worktree
    cmd_rebase --> Paths
    cmd_rebase --> core_checkout
    cmd_rebase --> core_commit
    cmd_rebase --> core_graph
    cmd_rebase --> core_identity
    cmd_rebase --> core_merge
    cmd_rebase --> core_refs
    cmd_rebase --> core_tree
    cmd_reset --> Paths
    cmd_reset --> core_commit
    cmd_reset --> core_index
    cmd_reset --> core_refs
    cmd_reset --> core_tree
    cmd_reset --> core_worktree
    cmd_restore --> Paths
    cmd_restore --> core_fs
    cmd_restore --> core_index
    cmd_restore --> core_refs
    cmd_restore --> core_tree
    cmd_restore --> core_worktree
    cmd_rm --> Paths
    cmd_rm --> core_fs
    cmd_rm --> core_index
    cmd_status --> Paths
    cmd_status --> core_fs
    cmd_status --> core_index
    cmd_status --> core_refs
    cmd_status --> core_tree
    cmd_switch --> Paths
    cmd_switch --> core_checkout
    cmd_switch --> core_commit
    cmd_switch --> core_refs
    cmd_tag --> Paths
    cmd_tag --> core_identity
    cmd_tag --> core_objects
    cmd_tag --> core_refs
    core_checkout --> Paths
    core_checkout --> core_index
    core_checkout --> core_tree
    core_checkout --> core_worktree
    core_commit --> core_objects
    core_fs --> core_ignore
    core_graph --> core_commit
    core_identity --> core_config
    core_index --> core_fs
    core_index --> core_objects
    core_index -. "types" .-> core_tree
    core_merge -. "types" .-> core_tree
    core_tree --> core_commit
    core_tree --> core_objects
    core_worktree --> core_fs
    core_worktree --> core_objects
    core_worktree -. "types" .-> core_tree
```

There are no imports from one command handler into another. Core does not depend on commands. The dense paths through merge and rebase reflect orchestration: those handlers combine several reusable operations.

### Standard library — std::

This view groups standard-library paths by their second segment. For example, std::os covers the Unix metadata and permission extensions. Every file with an explicit std use is connected, including uses written inline rather than imported at the top.

```mermaid
flowchart LR
    s_main["main.rs"]
    s_main --> std_path["std::path"]
    s_main --> std_process["std::process"]
    s_lib["lib.rs"]
    s_lib --> std_path["std::path"]
    s_commands_add["commands/add.rs"]
    s_commands_add --> std_collections["std::collections"]
    s_commands_add --> std_fs["std::fs"]
    s_commands_add --> std_path["std::path"]
    s_commands_branch["commands/branch.rs"]
    s_commands_branch --> std_io["std::io"]
    s_commands_diff["commands/diff.rs"]
    s_commands_diff --> std_collections["std::collections"]
    s_commands_diff --> std_fs["std::fs"]
    s_commands_diff --> std_io["std::io"]
    s_commands_diff --> std_path["std::path"]
    s_commands_merge["commands/merge.rs"]
    s_commands_merge --> std_path["std::path"]
    s_commands_restore["commands/restore.rs"]
    s_commands_restore --> std_path["std::path"]
    s_commands_rm["commands/rm.rs"]
    s_commands_rm --> std_fs["std::fs"]
    s_commands_rm --> std_path["std::path"]
    s_commands_start["commands/start.rs"]
    s_commands_start --> std_fs["std::fs"]
    s_commands_start --> std_path["std::path"]
    s_commands_status["commands/status.rs"]
    s_commands_status --> std_collections["std::collections"]
    s_commands_status --> std_path["std::path"]
    s_commands_tag["commands/tag.rs"]
    s_commands_tag --> std_fs["std::fs"]
    s_core_checkout["core/checkout.rs"]
    s_core_checkout --> std_path["std::path"]
    s_core_commit["core/commit.rs"]
    s_core_commit --> std_path["std::path"]
    s_core_config["core/config.rs"]
    s_core_config --> std_env["std::env"]
    s_core_config --> std_fs["std::fs"]
    s_core_config --> std_path["std::path"]
    s_core_fs["core/fs.rs"]
    s_core_fs --> std_collections["std::collections"]
    s_core_fs --> std_fs["std::fs"]
    s_core_fs --> std_os["std::os"]
    s_core_fs --> std_path["std::path"]
    s_core_graph["core/graph.rs"]
    s_core_graph --> std_collections["std::collections"]
    s_core_graph --> std_path["std::path"]
    s_core_identity["core/identity.rs"]
    s_core_identity --> std_env["std::env"]
    s_core_identity --> std_path["std::path"]
    s_core_identity --> std_time["std::time"]
    s_core_ignore["core/ignore.rs"]
    s_core_ignore --> std_fs["std::fs"]
    s_core_ignore --> std_path["std::path"]
    s_core_index["core/index.rs"]
    s_core_index --> std_collections["std::collections"]
    s_core_index --> std_fs["std::fs"]
    s_core_index --> std_iter["std::iter"]
    s_core_index --> std_os["std::os"]
    s_core_index --> std_path["std::path"]
    s_core_merge["core/merge.rs"]
    s_core_merge --> std_collections["std::collections"]
    s_core_objects["core/objects.rs"]
    s_core_objects --> std_fs["std::fs"]
    s_core_objects --> std_io["std::io"]
    s_core_objects --> std_path["std::path"]
    s_core_objects --> std_str["std::str"]
    s_core_refs["core/refs.rs"]
    s_core_refs --> std_fs["std::fs"]
    s_core_refs --> std_path["std::path"]
    s_core_tree["core/tree.rs"]
    s_core_tree --> std_collections["std::collections"]
    s_core_tree --> std_path["std::path"]
    s_core_tree --> std_str["std::str"]
    s_core_worktree["core/worktree.rs"]
    s_core_worktree --> std_fs["std::fs"]
    s_core_worktree --> std_path["std::path"]
```

| Standard-library area | Job in Pit |
| --- | --- |
| `std::path` | Borrowed and owned repository/file paths. |
| `std::fs` | Read/write storage, metadata, directory traversal, permissions, deletion, and rename. |
| `std::collections` | Ordered snapshot maps/sets and history queues/visited sets. |
| `std::io` | Object compression stream traits and terminal detection. |
| `std::os::unix::fs` | Unix stat fields and executable permission handling. |
| `std::env` | HOME and identity environment variables. |
| `std::time` | Current identity timestamp. |
| `std::str` | Object type parsing and UTF-8 decoding. |
| `std::iter` | Index padding bytes. |
| `std::process` | Main's nonzero exit on handler failure. |

### External crates — direct application dependencies

```mermaid
flowchart LR
    e_main["main.rs"]
    e_main --> ext_clap["clap"]
    e_commands_add["commands/add.rs"]
    e_commands_add --> ext_hex["hex"]
    e_commands_commit["commands/commit.rs"]
    e_commands_commit --> ext_hex["hex"]
    e_commands_log["commands/log.rs"]
    e_commands_log --> ext_chrono["chrono"]
    e_commands_merge["commands/merge.rs"]
    e_commands_merge --> ext_hex["hex"]
    e_commands_rebase["commands/rebase.rs"]
    e_commands_rebase --> ext_hex["hex"]
    e_core_index["core/index.rs"]
    e_core_index --> ext_sha1["sha1"]
    e_core_objects["core/objects.rs"]
    e_core_objects --> ext_flate2["flate2"]
    e_core_objects --> ext_hex["hex"]
    e_core_objects --> ext_sha1["sha1"]
    e_core_tree["core/tree.rs"]
    e_core_tree --> ext_hex["hex"]
```

| Crate | Why it is used |
| --- | --- |
| `clap` | Argument parsing and command derives in main. |
| `chrono` | Human-readable commit dates in log. |
| `flate2` | zlib compression/decompression of loose objects. |
| `hex` | Conversion between raw object IDs and hexadecimal text. |
| `sha1` | Established object-ID calculation and the index checksum. |

[Cargo.toml](../Cargo.toml) declares these direct dependencies; [Cargo.lock](../Cargo.lock) records resolved versions and their transitive dependencies.

## Storage and compatibility

```text
.pit/
├── HEAD                  Symbolic branch name or detached commit ID
├── index                 Version-2 staged entries, created when saved
├── config                Optional local settings
├── objects/xx/<suffix>   zlib-compressed loose objects
└── refs/
    ├── heads/<name>      Local branch tips
    ├── tags/<name>       Commit IDs or annotated-tag object IDs
    └── remotes/          Created by start; no remote command workflow
```

Global settings are read from `$HOME/.pitconfig`. Working-file selection uses the root `.pitignore`. Neither belongs inside the stored object format.

Blobs hold bytes; trees hold names, modes, and object IDs; commits hold tree/history metadata; annotated tags hold a target and tagger message. Object IDs let multiple snapshots reference the same stored content. Reference files make names movable without rewriting existing commits.

Git can inspect the supported on-disk formats by selecting the metadata directory:

```bash
GIT_DIR=.pit git log
GIT_DIR=.pit git ls-files
```

These commands use the Git installation on the machine. Git-style storage does not mean complete Git feature support: Pit reads loose objects and loose refs, not packfiles or packed refs. See the [README compatibility discussion](../README.md) for tested usage and the individual guides for command behavior.

## Boundaries worth knowing

> [!WARNING]
> Repository updates are not a single transaction. A later failure can leave files, index entries, references, or unreferenced objects in an intermediate state. The command guides describe the relevant write order.

The implementation uses Unix metadata APIs. File mode detection recognizes symbolic links, but working-file writes currently materialize ordinary files rather than reconstructing symlinks.

Merge decisions compare whole-file mode/ID pairs, not individual lines. The history helper returns the first shared ancestor found by its search rather than a complete set of best merge bases. Rebase follows first parents and has no continue/abort state. Conflict continuation is incomplete; the merge guide explains the mismatch between its recovery message and current staging/commit behavior.

Checkout performs specific local-change checks before applying files; reset's hard mode applies without those checks. The index cache can skip content reads based on size, mode, and modification time. These details matter when reasoning about preservation of local changes.

## Build and inspect the implementation

```bash
cargo build
cargo run -- --help
cargo test
cargo clippy --all-targets
cargo doc --no-deps
```

The package/binary name is `Pit`; a normal local build produces `target/debug/Pit`. Source guides use the shorter `pit` command spelling. There are currently no dedicated Rust tests, so a successful cargo test alone does not demonstrate command correctness.

The retained [benchmark script](../scripts/benchmark.py) builds an optimized binary, runs generated-file workloads for Pit and Git, records wall/CPU time and peak memory, and validates selected results outside timings. Its Linux measurement requirements and recorded workload are explained in the [README](../README.md). Generated benchmark data belongs under target; [performance.svg](performance.svg) is the chart used by the README.
