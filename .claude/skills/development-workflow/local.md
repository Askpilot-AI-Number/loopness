# development-workflow: the rules of this repository

## The rules of `AGENTS.md` for a standalone session only

These lines of `AGENTS.md` apply only when a person works with you directly. In a dispatched session, do not do them:

- Rule 4: "Push the branch and open 1 pull request."
- "The method of a session", step 1: "Start from `main` after a `git pull`."
- "The method of a session", step 2: "get the approval of the maintainer".
- "The method of a session", step 6: "Get a review from a reader with a new context". The Architect sends the review to `codereview`.
- "The method of a session", step 8: "Commit on the branch, push it, open the pull request".

In a dispatched session, git is read-only. You leave the changes uncommitted, and you report DONE to the Architect.

## The tests

- The integration tests are in `tests/`, 1 file for each area. The helpers are in `tests/common/`, and the test data is in `tests/fixtures/` (the folder `tests/`).
- Each behavior has a scenario in `docs/scenarios/<area>.md`, and each scenario has 1 test. The name of the test starts with the ID in lower case, for example `sc3_...` (`AGENTS.md`, rule 7).
- The scenario IDs of `docs/scenarios/` and of a task bundle can have the same number. If they do, ask the Architect which ID the test name gets.
- A test that needs tmux starts its own server with `tmux -L <name>`. It never uses the tmux server of the person (`AGENTS.md`, "The checks").
- Some tests fail under load (`docs/quality.md`, "The mutants of a full file"). Do not run 2 test commands at the same time.

## The mutation check

**Do not run a mutant on macOS.** A mutant can fill the memory and stop the computer, and the open work of the person is then lost (`docs/quality.md`, "The mutants of a full file"; `AGENTS.md`, "The method of a session", step 5). This rule replaces the mutation check of the skill on macOS.

- The CI job `mutants` runs the mutants of the changed code of each pull request (`.github/workflows/ci.yml`).
- Write this line in the report: `Mutants: not run (macOS: docs/quality.md). The CI job runs them.`

## The checks that the service profile does not have

- `sh scripts/scan.sh`: the leak scan. It must pass (`AGENTS.md`, rule 5). Only the maintainer adds a text to `scripts/scan-allow.txt`.
- `sh scripts/quality.sh`: 100% line coverage and a CRAP of 10 or less for each function of `src/` (`docs/quality.md`). It runs all the tests. In a dispatched session, do not run it: the gate of the review runs the coverage.
- The check needs cargo-llvm-cov 0.9.4 and tmux 3.7c (`docs/quality.md`, "The commands").

## The documents

- `docs/guide/` is for the users, `docs/ARCHITECTURE.md` has the modules, and `docs/scenarios/` has the behavior (`AGENTS.md`, "The repository").
- A change of a behavior also updates `README.md`, `docs/guide/` and `CHANGELOG.md` (`AGENTS.md`, "The method of a session", step 7).
- Do not change `.github/workflows/release.yml` by hand: `dist generate` writes it from `dist-workspace.toml` (`docs/release.md`).

## The code

- A fact about a language, an AI agent CLI or a tool is data in `assets/catalog/`, not a branch in the code (`AGENTS.md`, rule 9).
- The code builds on Linux, macOS and Windows (`AGENTS.md`, rule 12).
