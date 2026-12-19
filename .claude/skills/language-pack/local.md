# language-pack: the rules of this repository

- **Do not run a mutant on macOS**, also not in a temporary copy. A mutant can fill the memory and stop the computer, and the open work of the person is then lost (`docs/quality.md`, "The mutants of a full file"; `AGENTS.md`, "The method of a session", step 5). This rule applies to the agent of the service and to `codereview`. Judge the tests by their text and by the coverage. The CI job `mutants` runs the mutants of each pull request (`.github/workflows/ci.yml`).
- **Use `--locked`** with each `cargo` command that builds, as the CI does (`.github/workflows/ci.yml`).
- **After a move of the repository folder,** the tests can fail with `No such file or directory` for `target/debug/loopness`. The cause: the old test programs have the old path. The person runs `cargo clean -p loopness`. Do not run `cargo clean` with no `-p`: `target/` also has folders that a build does not make.
- **Some tests fail under load** (`docs/quality.md`, "The mutants of a full file"). Do not run 2 test commands at the same time.
