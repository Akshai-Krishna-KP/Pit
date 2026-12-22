# Log — read the first-parent history

**Handler:** [`src/commands/log.rs`](../../src/commands/log.rs) · [Command guide](mod.md)

Log starts at HEAD and prints one stored commit at a time. It follows the first parent at a merge, giving a single history chain rather than a graph of every branch.

## From the user's terminal

**Before running:** use an initialized repository with at least one current commit.

```bash
pit log
```

Each record shows its full ID, author, formatted date, and indented message. Only the first record is decorated with `(HEAD -> branch)` or `(HEAD)`.

> [!NOTE]
> A merge commit can name several parents, but this display follows only the first. Commits reachable solely through other parents are not visited.

## Execution flow

```mermaid
flowchart LR
    S0["Resolve HEAD"] --> S1
    S1["Read current commit"] --> S2
    S2["Format author and date"] --> S3
    S3["Print record"] --> S4
    S4["Follow first parent"]
```

## Functions and control flow

### `run()` — stream records from HEAD to the root

`main` calls this argument-free handler, which returns `Result<(), String>`. It resolves HEAD, requires a commit, and prepares the decoration for the first record.

The loop calls `read_commit`, formats the author fields, and prints the ID, author, date, and message lines. Trailing message whitespace is trimmed before display. It then selects `parents.first()` as the next ID; a parentless commit ends the loop.

This function does not call core/graph because it needs one ordered chain, not an ancestor set. It does not load directory trees or file contents.

### `author_display(raw_author)` — separate identity and time

Called by `run`, this helper returns `(String, String)` for the display identity and date. It splits the raw author header from the right into timezone, timestamp, and the remaining name/email text. Names containing spaces stay together.

If there are three parts, it parses the timestamp, defaulting to zero on failure, and calls `format_git_date`. Otherwise it keeps the raw author text and returns an empty date.

### `format_git_date(ts, tz)` — make the date readable

Called by `author_display`, this helper gives Chrono the timestamp and offset, then formats weekday, month, day, clock time, year, and offset. If parsing fails, it displays the supplied numeric timestamp and offset instead. It returns a string rather than failing the whole log.

## How core modules take part

**[refs](../core/refs.md)** — `resolve_head` chooses the starting commit and branch decoration.

**[commit](../core/commit.md)** — `read_commit` supplies author, message, and parent IDs for each iteration.

**[objects](../core/objects.md)** — Participates indirectly through commit reading; only commit bodies are needed.

## Data carried through the command

`current: String` is the moving commit ID. `is_first` controls the single HEAD decoration. The parsed `Commit` holds one record at a time; the author helper returns two owned display strings. No history collection is retained.

## Repository changes and output

Prints history without updating objects, references, the index, or working files. There is no pager, limit flag, or graph display in this implementation.

## When the command cannot finish

An unborn HEAD returns `No commits yet`. Missing or malformed commit objects stop traversal and reach the CLI error path. Earlier records can already be visible. Malformed author date fields use the display fallbacks described above instead of returning an error.
