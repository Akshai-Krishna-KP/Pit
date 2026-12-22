# Contributing to Pit

Read the [project architecture](docs/README.md), the relevant [command guide](docs/commands/mod.md), and the [core module guides](docs/core/mod.md) before making changes. Contributions must preserve the existing coding style and module boundaries. Changes that disregard these rules need revision before they can be accepted.

## Keep the structure intact

1. **Command modules must not depend on one another.** A file in `src/commands` must never import or call another command handler.
2. **Put reusable code in `src/core`.** If two operations need the same logic, share one core implementation. Do not copy a helper into multiple commands.
3. **Keep each module focused.** Command handlers arrange operations and present results. Core modules implement shared behavior and must not depend on command handlers. Place a function with the module responsible for its work; use a new core file when it has a distinct responsibility.
4. **Preserve `main.rs`.** Its layout and style are intentional. Do not reformat or reorganize it, move business logic into it, or add commands without prior agreement from the maintainer.
5. **Use the existing repository-path conventions.** Use `RepoPaths` for shared metadata locations. Do not introduce competing root-discovery or path-building schemes as an incidental change.

## Match the coding style

- Use four-space indentation, `snake_case` for functions and modules, and `PascalCase` for types and enum variants.
- Follow the surrounding code's imports, signatures, error handling, and control flow. Command entry points use `run(...) -> Result<(), String>`; return failures to the existing CLI error path.
- Keep functions straightforward. Prefer clear names, early returns, and explicit steps over clever expressions or unnecessary abstraction.
- Follow DRY strictly. Remove superseded implementations, unused imports, dead code, and commented-out experiments. Do not add unused helpers or speculative features.
- Keep small-function comments brief. For a longer function, explain its purpose and approach above it, then add short comments at major steps. Explain decisions and data flow in plain language; do not narrate every line.
- Keep patches focused. Avoid unrelated renames, dependency changes, file moves, and formatting churn. Format changed code while preserving the intentional layout of `main.rs`.

## Verify behavior

Run the relevant checks from the repository root:

```bash
cargo build --locked
cargo test --locked
cargo clippy --all-targets --locked
git diff --check
```

There is currently no dedicated Rust test suite or coverage threshold. For behavior changes, add focused regression tests where useful and exercise the affected command in a disposable directory using the built binary's absolute path. Never test destructive operations against your development checkout.

Check the resulting working files, index, objects, and references as appropriate. For storage-format changes, verify supported Git interoperability with `GIT_DIR=.pit`. For failure paths, check what was written before the error, not only the exit message. Report existing warnings separately from warnings introduced by the patch.

## Keep documentation accurate

Update the matching files in `docs/commands` and `docs/core` when behavior, functions, or dependencies change. Update the architecture diagrams when module relationships change. Keep README content useful to general users.

Performance claims must come from actual measurements with the workload and method recorded. Do not invent numbers or describe an untested assumption as a result.

## Submit a focused pull request

Use a short, descriptive commit message, such as `Fix restore handling for missing files`. A formal prefix is not required.

The pull request must explain the problem, the resulting behavior, and how it was checked. Include reproduction steps or CLI examples for behavior changes, link a related issue when applicable, and identify any limitations or compatibility effects. Screenshots are only needed when they help demonstrate an output change.

## Contribution terms

Pit uses the [Unlicense](LICENSE). Submit contributions under those same terms, and only contribute work you have the right to release. Third-party dependencies retain their own licenses.
