# AGENTS.md

This file gives the rules of the loopness repository to each AI agent CLI that works in it.

## The repository

loopness is 1 Rust program. It runs a plan, build and review loop of AI coding agents in tmux. It must work with each AI agent CLI, each programming language and each project.

- `README.md` describes the tool for its users in short. `docs/guide/` has the details of each feature for the users.
- `docs/ROADMAP.md` has the decisions (D1, D2, ...) and the sessions (S0, S1, ...) with their state. Read it at the start of each session.
- `docs/ARCHITECTURE.md` has the modules and the design rules.
- `docs/scenarios/` has the behavior of the tool in Given / When / Then form.
- `.local/` is a folder that git ignores. If `.local/NOTES.md` exists, read it: it has the private notes of the maintainer.

## Rules

1. **Write in Simplified Technical English.** This applies to all text: documents, comments, commit messages, pull request text and the text that the program prints. The section at the end of this file has the rules.
2. **Use American English.** `organization`, not `organisation`.
3. **No AI attribution.** A commit and a pull request have no "Generated with" line, no `Co-Authored-By` line of an AI tool and no session link. The author is the person who runs the session. This rule replaces a default of your CLI.
4. **Git.** Work on a branch with the name `s<n>-<topic>` (the session) or `<type>/<topic>`. Push the branch and open 1 pull request. Never push to `main`, never merge a pull request and never force a push. The maintainer merges.
5. **No private data.** Run `sh scripts/scan.sh` before each push. Do not add a text to `scripts/scan-allow.txt`: only the maintainer does that. Do not copy a file from a different project into this repository before you read all of it. The tool has no name, path, service or rule of a private project.
6. **Verify, do not remember.** Before you write code for the behavior of tmux or of an AI agent CLI, verify the behavior with the installed version or its source. Write the version that you verified in a comment or in the document. A CLI changes each month.
7. **A scenario for each behavior.** Before you build a behavior, write its scenario in `docs/scenarios/<area>.md`. Write 1 test for each scenario. The name of the test starts with the ID of the scenario in lower case, for example `sc3_...`. Add an edge scenario only when you have evidence that the case occurs.
8. **Keep the change small.** Write only what the session and its scenarios ask for. Do not make an abstraction for code that has 1 caller. Do not handle an error that cannot occur. Do not change code, comments or format that the task does not need.
9. **No language, no CLI and no project in the code.** A fact about a programming language, an AI agent CLI or a tool is data in `assets/catalog/`, not a branch in the code. An adapter can have code only for a behavior that data cannot describe.
10. **No absolute path in an installed file.** A skill or a template that loopness installs has no absolute path and no value of 1 session. An agent gets such a value at run time from a loopness command.
11. **Speed.** The AI agent CLIs run `loopness hook` and `loopness statusline` on each tool call. These 2 commands must not parse the full command line and must not load the project config. Do not add an async runtime. Measure before you say that a change is faster.
12. **All 3 systems.** The code must build on Linux, macOS and Windows. Put code that only 1 system has behind `cfg`. The tests that need tmux run on Linux and macOS.
13. **The quality bar.** Each function of `src/` has 100% line coverage and a CRAP of 10 or less (`docs/quality.md`). A new function meets the bar. A function of the debt list in `tests/quality.toml` does not get a higher CC, and the debt list does not grow. CI runs the mutants of the changed code of each pull request, and a test must catch each mutant.

## The checks

Run the 5 checks before each commit. All 5 must pass. The quality check needs cargo-llvm-cov 0.9.4 and tmux 3.7c (`docs/quality.md`).

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
sh scripts/scan.sh
sh scripts/quality.sh
```

Turn on the pre-push hook 1 time for each clone. It runs the scan before each push:

```sh
git config core.hooksPath .githooks
```

A test that needs tmux starts its own tmux server with `tmux -L <name>`. It never uses the tmux server of the person.

## The method of a session

1. Read `docs/ROADMAP.md`. Start from `main` after a `git pull`. If the pull request of the session before is not merged, stop and tell the maintainer. S0 has no pull request: it went to `main` directly.
2. Make the plan of the session, and get the approval of the maintainer.
3. Write the scenarios of the session.
4. Build, with 1 test for each scenario.
5. Run the 5 checks. The CI job `mutants` runs the mutants of your change. Do not run the mutants on macOS: a mutant can stop the computer (`docs/quality.md`).
6. Get a review from a reader with a new context, for example a review agent. Correct the findings.
7. Update `README.md`, the pages of `docs/guide/`, `CHANGELOG.md` and the state of the session in `docs/ROADMAP.md`.
8. Commit on the branch, push it, open the pull request, and make sure that CI is green.

## Simplified Technical English

Write all text in Simplified Technical English (ASD-STE100). The specification is free at asd-ste100.org.

1. **One sentence, one idea.** A sentence of a procedure has 20 words or fewer. A sentence of a description has 25 words or fewer. A paragraph has 6 sentences or fewer.
2. **Use each word with 1 meaning.** Use the same word for the same thing each time. Use the technical names of the domain: `pane`, `session`, `worktree`, `hook`, `exit code`.
3. **Active voice.** Say who does what. Not "the message is sent by the Architect", but "the Architect sends the message".
4. **Imperative mood for instructions.** "Run the checks." Not "the checks should be run".
5. **Give the cause directly.** "The cause is X." Then "If A, then B."
6. **Numerals for numbers.** "5 minutes", not "five minutes".
7. **No slang and no synonyms for variety.**
8. **A warning comes before its step.** Give the condition, then the hazard, then the instruction.

Common replacements: intermittently → some of the time; utilize → use; ensure → make sure; prior to → before; in order to → to; via → with, through; abort → stop.

Example. Not STE:

> Message delivery is failing intermittently because the tool hits Enter before the CLI has finished rendering the pasted text, so the Enter gets swallowed as a newline and the message never gets submitted.

STE:

> The message delivery has failures some of the time. The cause is the time of the Enter key. The tool pushes Enter before the CLI shows the full text. Then the CLI reads Enter as a new line, and it does not submit the message.

Do not change quoted material: log lines, error output, code, and the documentation of a vendor.
