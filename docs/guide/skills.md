# Skills and instruction files

[← README](../../README.md)

Each agent gets its rules and its skills in its own folder. Each supported CLI reads them. The text is the same for each project and each language: the facts of your project are in files that your project owns.

## Skills

- A skill is a folder with instructions for 1 type of task. Examples: `teamwork` (take work from the Architect), `development-workflow` (build and test), `codereview`, `gitpush`.
- loopness copies the skills of each role into the folder of each agent: `.claude/skills/<skill>/`. The text of a skill is the same for each project and each language. Your own skills in that folder stay.
- `.agents/skills` is a link to `.claude/skills`: Claude Code reads `.claude/skills`, and the other 4 CLIs read `.agents/skills`. Git does not see the link: loopness adds it to `.git/info/exclude`. A real `.agents/skills` folder of yours stays, and loopness tells you that it makes no link there.
- The Architect has these skills: `product` (plan a feature and write its scenarios and task files), `delegate` (send the work and keep the board current), `communicate` (read the pane of an agent), `discussion` (talk, change nothing), `clearall` (clear each agent pane), `pane-position`, `pane-save-grid` and `loopness-init` (the first-run setup).
- Each service has these skills: `teamwork` (take work from the Architect), `development-workflow` (plan, build test-first, the checks and the reports), `communicate` (send a report or a question), `discussion`, and the 4 git skills. The git skills work only when you ask in a standalone session: `gitpush` (commit on a feature branch, then a pull request into the integration branch and a merge; in the trunk flow, into the release branch), `gitbranchpush` (commit and push the branch, no pull request), `gitpr` (release the integration branch with a version title) and `gitbranchpr` (release the current branch). In a session that the Architect started, the agent never commits.
- A `local.md` in the folder of a skill (for example `.claude/skills/gitpr/local.md`) has the rules of your repository for that skill: the form of the release title, the deploy flags, the test folders. It wins over the skill, but never over the rules of a dispatched session. Your project owns it: `loopness update` never changes it.

## Instruction files

- The rules of each agent are in `AGENTS.md`. loopness writes 1 marked block in the `AGENTS.md` of each agent folder: the Architect, `codereview` and each service. It changes only that block, so your own text before and after it stays.
- Claude Code reads `CLAUDE.md`, not `AGENTS.md`. So each agent folder also gets a `CLAUDE.md` with the 1 line `@AGENTS.md`. A `CLAUDE.md` with your text and no `AGENTS.md` becomes `AGENTS.md` (init shows the rename in its plan). With text in both files, loopness changes neither, and it tells you to merge them.
- With a service at the project root (`path = "."`), Claude Code asks 1 time in each agent folder below it if it can load the `AGENTS.md` of the root: "Allow external CLAUDE.md file imports?".
- A format check that reads Markdown files also checks the files of loopness: for example `prettier --check .`, or `ruff format` with the Python code blocks of Markdown. Then the CI of a repository fails after the commit of these files. `/loopness-init` finds such a check, and it proposes the ignore lines (`.claude/`, `AGENTS.md`, `CLAUDE.md`) for your yes.
- A service whose folder is missing for a time keeps its entries in the lock. A service that you remove keeps its `CLAUDE.md`, so Claude Code still reads its `AGENTS.md`.
- The blocks have the CLIs of the loopness catalog only: git keeps the blocks, so a CLI of your local catalog does not go into them.
- The facts of your project are in files that your project owns: the service profile in `loopness.toml`, and a `local.md` next to a skill. `/loopness-init` writes their first version.

## The writing rule

The agents write in Simplified Technical English: short sentences, active voice, 1 word for 1 thing. init asks, and the default is on. `ste = true` in `[agents]` of `loopness.toml` puts the rules of Simplified Technical English into each block. `ste = false` removes them at the next `loopness update`.

## Language packs

loopness finds the main language of each repository, and it installs a language pack for it. A language pack has the usual check commands, the test name of a scenario and the traps of that language.

- Python, TypeScript and JavaScript, Rust, Go and Java have a curated pack. For a different language, `/loopness-init` writes a pack from a template, and you read it.
- The language of a service is `language` in its table of `loopness.toml`. `init` finds it for a new service, and `service add` for the service that it adds, from the files of the folder.
- `loopness service set api --language rust` changes it, and `--language ""` removes it. A value that you set stays, also no language: `init` again does not change it.
- `loopness info` shows the key and the name, for example `language: rust (Rust)`. `loopness update` installs the language pack of that language as the skill `language-pack` of the service.

## The service profile

The commands of the checks of each service are in its table of `loopness.toml`. The agent runs them with `loopness exec` before each report, the review gate runs them, and `loopness info` shows them.

```toml
[[services]]
name = "api"
path = "api"
exec = "host"

[services.checks]
lint = "cargo clippy -- -D warnings"
tests = "cargo test"
coverage = "cargo llvm-cov --lcov --output-path lcov.info"
coverage_report = "lcov.info"
```

`loopness service set api --tests "cargo test" --lint "cargo clippy"` sets them. An empty value removes a command. The keys are `lint`, `format` (a check that changes no file), `types`, `tests` and `coverage`, and `coverage_report`: the file that the `coverage` command writes, from the folder where it runs. With `coverage` and `coverage_report`, the gate runs the `coverage` command in place of the `tests` command, so the suite runs 1 time, and the CRAP check reads the report.

Each command is a line for `sh -c`. The agent runs it with `loopness exec sh -c '<command>'`, in the place where the service runs its commands. `loopness exec` runs each command, so your CLI asks you before each run. If you allow `loopness exec` in the settings of your CLI, an agent can run each command with no question, not only the checks. Allow it only when you accept this risk.
