# Config — read and write repository settings

**Handler:** [`src/commands/config.rs`](../../src/commands/config.rs) · [Command guide](mod.md)

The config command selects a setting and its scope. Parsing and file editing are delegated to core/config, which also supplies settings to commit identity lookup.

## From the user's terminal

**Before running:** use an initialized repository, including for `--global` operations under the current CLI guard.

```bash
pit config user.name "Alex"
pit config user.name
pit config --global user.email "alex@example.com"
```

Pass a value to write a setting; omit it to read. Normal reads prefer local values and fall back to global values. `--global` selects only the user configuration file.

> [!NOTE]
> The parser supports simple section/key settings. Quoting, includes, and the full Git configuration grammar are not implemented.

## Execution flow

```mermaid
flowchart LR
    S0["Split section.key"] --> S1
    S1["Choose read or write"] --> S2
    S2["Select configuration source"] --> S3
    S3["Print value or save setting"]
```

## Functions and control flow

### `run(key, value, global)` — separate operation from scope

The handler accepts a borrowed key, optional borrowed value, and scope flag. It returns `Result<(), String>`. `parse_config_key` first splits the key at its first dot and requires nonempty section and field names.

A supplied value selects writing. The handler chooses `.pit/config` or the path returned by `global_config_path`, calls `write_config_value`, and returns without printing a success message. The core writer replaces the first matching setting, inserts a missing key into an existing section, or adds a section.

With no value, the handler selects a read path. Global-only reads call `read_config_value` directly. Normal reads call `effective_config_value`, which tries local then global. A found value is printed with a newline; absence becomes a key-not-found error.

**Why scope matters:** writing a local value does not edit the global file. Reading without `--global` can still return a global value when no local value was found.

## How core modules take part

**[config](../core/config.md)** — `parse_config_key` validates the argument shape; path and lookup helpers choose sources; `write_config_value` edits the text. Identity later reuses the same lookup logic.

## Data carried through the command

Borrowed section/key slices point into the original argument. `Option<&str>` selects reading or writing; `Option<String>` represents a lookup result. `PathBuf` owns a selected global path when HOME is available.

## Repository changes and output

Writes modify `.pit/config` or `$HOME/.pitconfig`, creating parent directories if needed. Reads only print the value. No object, index, reference, or working-file changes are involved.

## When the command cannot finish

Keys without a dot or with an empty part are rejected. A global write requires HOME. Missing values produce a key-not-found error; unreadable files are treated as having no value on reads. The writer treats unreadable existing content as empty and writes the result directly, so a failed operation has no rollback.
