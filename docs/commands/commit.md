# Commit — turn staged files into recorded history

**Command:** `pit commit -m "Save notes"`  
**Handler:** [`src/commands/commit.rs`](../../src/commands/commit.rs)  
**CLI entry:** [`src/main.rs`](../../src/main.rs) · [Command guide](mod.md)

Commit connects the staged snapshot to history. The command coordinates the index, tree storage, identity, commit record, and branch pointer in that order.

> [!NOTE]
> Commit saves the versions selected by `pit add`. Editing a file after staging does not automatically include the newer contents.

## From the user's terminal

**Before running:** use an initialized Pit repository, stage the intended file versions, and provide an author name and email through configuration or `PIT_AUTHOR_*` variables. After the first commit, the staged snapshot must differ from HEAD.

```bash
pit commit -m "Save notes"
# Equivalent long option:
pit commit --message "Save notes"
```

`-m` / `--message` is required. The quoted text becomes the commit message. The command saves the entire staged snapshot, so no file paths are passed here.

Illustrative success output, with a placeholder for the generated ID:

```text
[refs/heads/main <7-character ID>] Save notes
```

On a detached HEAD, the prefix becomes `[detached HEAD <7-character ID>]`. The ID depends on the snapshot, history, identity, time, and message.

## The journey from input to saved commit

```mermaid
sequenceDiagram
    actor User
    participant CLI as main.rs
    participant Command as commands/commit.rs
    participant Index as core/index
    participant Tree as core/tree
    participant Refs as core/refs
    participant Identity as core/identity
    participant Commit as core/commit
    participant Objects as core/objects
    User->>CLI: pit commit -m "Save notes"
    CLI->>CLI: Parse arguments and require .pit
    CLI->>Command: run(message)
    Command->>Index: load, then to_tree_map
    Index-->>Command: Resolved staged paths, modes, IDs
    Command->>Tree: write_tree_from_map
    Tree->>Objects: Store directory tree objects
    Tree-->>Command: Root tree ID
    Command->>Refs: resolve_head
    Refs-->>Command: Branch reference and optional parent ID
    opt Parent exists
        Command->>Commit: read_commit(parent)
        Commit->>Objects: Read parent object
        Command->>Command: Reject identical root tree
    end
    Command->>Identity: current_identity
    Identity-->>Command: Name, email, timestamp, UTC offset
    Command->>Commit: Commit.write
    Commit->>Objects: Store commit object
    Commit-->>Command: New commit ID
    Command->>Refs: update_head_ref
    Command-->>User: Print reference, short ID, message
```

The diagram shows the successful path. Each fallible step can return early; the handler prints success only after the reference update succeeds.

## Handler function — `run(message)`

`run` is the only function defined in this command module. `main` calls it after parsing `Commands::Commit` and checking that `.pit` exists. Its job is to carry a staged snapshot through storage and then connect the resulting commit to the current history.

| Function boundary | Meaning |
| --- | --- |
| `message: &str` | Borrows the message parsed by the CLI. |
| `Ok(())` | The commit was stored, its reference updated, and its summary printed. |
| `Err(String)` | A step failed; `main` prints the error and exits with code `1`. |

The handler uses `?` to pass failures back to `main` immediately. It does not catch an error and continue with later steps. This matters most at the end: a failed reference update must not produce a success message.

### 1 · `Index::load` → `Index::to_tree_map` · Select the saved versions

`RepoPaths::open()` supplies the metadata locations for the current directory. `Index::load` reads the staging file into entries containing paths, blob IDs, file modes, and cached disk metadata. A missing index yields an empty collection, which this handler rejects.

Next, `to_tree_map` checks every entry's stage. Stage zero is the ordinary staged version; any nonzero stage means an unresolved version, so conversion stops with an error. For resolved entries, it collects just the path, mode, and blob ID.

**Why convert?** Tree storage needs the file versions and directory names. Modification times, inode numbers, and other index cache fields do not belong in the saved snapshot.

**Follow one file:** if `notes.txt` was staged and then edited again, its index entry still names the earlier blob. That earlier version is what reaches the tree map; this step does not read the newer disk contents.

### 2 · `write_tree_from_map` · Turn paths into a directory snapshot

The command passes the resolved map to tree storage. A flat path such as `src/main.rs` becomes a `src` directory node containing a `main.rs` file node. Paths that share a directory reuse that node.

Tree storage writes the deepest directories first. Once a child directory has an object ID, its parent can store that ID in its own entry. Each entry contains a mode, name, and raw object ID; directory-aware sorting gives the stored tree its expected ordering.

The returned root ID identifies the complete staged directory structure. The handler hex-encodes it for the commit's text header. File contents remain in the blobs created during staging.

**Result of this step:** stored tree objects and one root tree ID. There is still no new history record or branch update.

### 3 · `resolve_head` → `read_commit` · Connect to existing history

`resolve_head` answers two separate questions: which reference HEAD follows, and which commit currently occupies that position. Keeping both values lets the handler preserve an attached branch while later advancing its tip.

| HEAD state | `head_ref` | `parent_hash` |
| --- | --- | --- |
| Before the first commit on main | `Some("refs/heads/main")` | `None` |
| Attached to an existing main | `Some("refs/heads/main")` | Current commit ID. |
| Detached at a commit | `None` | Current commit ID. |

When a parent exists, `read_commit` recovers its root tree. The handler compares that ID with the newly built root. Equal IDs mean the staged snapshot is unchanged, so execution stops. A first commit skips this comparison because there is no parent.

**User-visible detail:** the rejection says `nothing to commit, working tree clean`. The actual check compares staged and committed snapshots; unstaged edits may still exist on disk.

### 4 · `current_identity` → `Commit::write` · Record who saved what

`current_identity` resolves name and email independently: nonempty `PIT_AUTHOR_*` values take precedence, followed by local and global configuration. It then adds the current Unix timestamp and the UTC offset `+0000`.

The handler places that same identity into both author and committer fields. It turns the optional previous ID into a parent vector: empty for the first commit, otherwise one element. Together with the root tree and message, these fields form the `Commit` value.

`Commit::write` formats the headers, including one line for each parent, and calls `write_message_object`. That helper separates headers from the message with a blank line, ensures a final newline, and asks object storage to save the record. Object storage returns an ID; the commit writer returns its hexadecimal spelling to the handler.

**Why save before updating HEAD?** The reference should point to the completed commit object. At this point the record exists, but the branch has not moved yet.

### 5 · `update_head_ref` · Publish the record and print the result

The handler passes the new ID and the earlier `head_ref` to `update_head_ref`. When attached, it overwrites the branch's reference file and leaves symbolic HEAD pointing to that branch. When detached, it writes the ID directly into HEAD.

Only after that write succeeds does `run` print the reference label, the first seven ID characters, and the message. It returns `Ok(())`, allowing `main` to finish normally.

**Responsibility boundary:** reference writing does not restore files or save an index. This command has already selected its snapshot and leaves the working files and staging file untouched.

## Core components — each one's job

| Component | How commit uses it | Dependency path |
| --- | --- | --- |
| [index](../core/index.md) | Load staged entries and reject unresolved versions through `to_tree_map`. | Direct call from handler. |
| [tree](../core/tree.md) | Build and store the directory snapshot. | Direct call; recursively uses object storage. |
| [refs](../core/refs.md) | Resolve current history position and advance the selected pointer. | Direct calls before and after record creation. |
| [identity](../core/identity.md) | Produce timestamped author/committer text. | Direct call. |
| [config](../core/config.md) | Supply local/global name and email when environment values are absent. | Indirect, through identity. |
| [commit](../core/commit.md) | Read the parent record and write the new one. | Direct calls. |
| [objects](../core/objects.md) | Read the parent and store tree/commit bodies as compressed loose objects. | Indirect, through tree and commit. |

The command handler decides the order and user-facing result. Core modules perform the reusable operations. No other command handler is called.

## Data passed between the steps

| Value | Holds | Why it is needed |
| --- | --- | --- |
| `RepoPaths` | Object, index, and metadata paths. | Keeps filesystem locations consistent. |
| `Index` | Staged entries and cached file details. | Source of the next snapshot. |
| `TreeMap` | Path → mode and blob ID. | Transfers staged versions into tree serialization. |
| `head_ref` / `parent_hash` | Optional branch reference and previous commit ID. | Chooses the publication destination and history parent. |
| `Commit` | Root tree, parents, identities, message. | Defines the saved history record. |
| `commit_hex` | Newly stored commit ID. | Becomes the new branch tip or detached HEAD. |

## What changes in the repository?

| Location | Effect |
| --- | --- |
| `.pit/objects/` | May gain directory tree objects and the new commit object; existing IDs are reused. |
| `.pit/refs/heads/<branch>` | Receives the new commit ID when HEAD follows a branch. |
| `.pit/HEAD` | Receives the ID when detached; stays symbolic when attached. |
| `.pit/index` | Read, without being rewritten by this command. |
| Working files | Their contents remain as they were. |

## When the command cannot finish

### Before the handler starts

Without `-m` / `--message`, Clap reports a missing required argument. If `.pit` is absent, `main` prints an error suggesting `pit start`. Neither case reaches `run`.

### When staging cannot form a commit

An empty staging collection stops the handler immediately. Entries with conflict stages stop `to_tree_map`, which names a conflicted path in its error. These checks prevent this command from building a commit out of unresolved staged versions.

If the staged tree matches the parent's tree, the handler reports `nothing to commit, working tree clean`. Changing only the message does not bypass that check; this command does not create an additional commit with the same snapshot.

### When identity or storage fails

A missing name or email produces an error identifying the missing setting. Failures while reading objects, writing trees or the commit, or updating the reference also return to `main`. It prints `Error: ...` to stderr and exits with code `1`; the success summary is not printed.

> [!WARNING]
> Tree objects are written before the unchanged-snapshot and identity checks. A later failure can leave unreferenced objects. If commit storage succeeds but updating the reference fails, the new record can exist without becoming HEAD. These writes are not one transaction.

**Current scope:** this handler records at most one parent, even when the index previously held merge conflicts. Creating a two-parent merge commit is handled separately by the merge command; this handler does not read merge-continuation metadata.
