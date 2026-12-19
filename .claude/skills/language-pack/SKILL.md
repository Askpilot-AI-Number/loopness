---
name: language-pack
description: The rules and the commands of Rust for this service - the usual check commands, the test name of a scenario, the tests of the change, the installed versions, and the mutation check. Load it with development-workflow for each code change of this service.
---

# Language pack: Rust

This pack gives the usual form of each command of Rust. The repository decides: use the commands of its CI and its Makefile first. `loopness info` gives the commands of the service profile, and they win over this pack. Run each command with `loopness exec sh -c '<command>'` (the `development-workflow` skill).

## The checks

| Check | The usual command | Note |
|---|---|---|
| `lint` | `cargo clippy --all-targets -- -D warnings` | Never add `--fix`. |
| `format` | `cargo fmt --all --check` | It changes no file. `cargo fmt` without `--check` rewrites files: it is not a check. |
| `types` | `cargo check --all-targets` | `clippy` also compiles the code, so many repositories have no separate type check. |
| `tests` | `cargo test` | A workspace: `cargo test --workspace`. |
| `coverage` | `cargo llvm-cov --lcov --output-path lcov.info` | The tool `cargo-llvm-cov`. It writes an LCOV report of the lines: `coverage_report = "lcov.info"`. |

- A repository with a `Cargo.lock` builds with the versions of the lock. The CI often adds `--locked`: use the flags of the CI.
- Never install a crate or a tool. If a check needs a tool, give the command to the person.

## The test name of a scenario

Start the name of the test function with the ID of the scenario in lower case:

```rust
#[test]
fn sc3_zero_credits_gives_402() {
    assert_eq!(charge(&account), 402);
}
```

The test checks each `Then` line with `assert!` or `assert_eq!`. Use the test places of the repository: a `#[cfg(test)]` module next to the code, or the `tests/` folder.

## The tests of the change

- The tests of a scenario: `cargo test sc3_`. The filter selects each test whose name has the text.
- 1 file of `tests/`: `cargo test --test billing`.

## The installed version

- `Cargo.lock` has the resolved version of each crate. `cargo tree -i <crate> --depth 0` prints it.
- Read the source of the version of `Cargo.lock` before you say what a crate does.

## The mutation check

- The copy needs no `target` folder: copy with `tar --exclude=./target -cf - . | tar -xf - -C "$d"`. Then `cargo` builds the copy again.
- Change 1 line with `perl -pi -e 's/old/new/' <file>`. First check that the old text is in the file: `grep -q 'old' <file> &&`.
- A mutant that does not compile is not caught: correct it, so that it compiles.

## The traps

- A test of a private function must be in the same module (`#[cfg(test)] mod tests`). A test in `tests/` sees only the public API.
- `cargo test` with a filter still compiles each test target: a compile error in a different test stops the run.
