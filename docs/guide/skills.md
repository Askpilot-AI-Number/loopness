# Skills and instruction files

[← README](../../README.md)

Each agent gets its rules and its skills in its own folder. Each supported CLI reads them. The text is the same for each project and each language: the facts of your project are in files that your project owns.

## How a skill works

- A skill is a folder with instructions for 1 type of task. Examples: `teamwork` (take work from the Architect), `development-workflow` (build and test), `codereview`, `gitpush`.
- Loopness copies the skills of each role into the folder of each agent: `.claude/skills/<skill>/`. The text of a skill is the same for each project and each language. Your own skills in that folder stay.
- `.agents/skills` is a link to `.claude/skills`: Claude Code reads `.claude/skills`, and the other 4 CLIs read `.agents/skills`. Git does not see the link: Loopness adds it to `.git/info/exclude`. A real `.agents/skills` folder of yours stays, and Loopness tells you that it makes no link there.
- An agent loads a skill when a message starts with its command, for example `/teamwork` (`$teamwork` in Codex). It also loads a skill when the task agrees with the description of the skill.
- A `local.md` in the folder of a skill (for example `.claude/skills/gitpr/local.md`) has the rules of your repository for that skill: the form of the release title, the deploy flags, the test folders. It wins over the skill, but never over the rules of a dispatched session. Your project owns it: `loopness update` never changes it.

## The skills of the Architect

The Architect has these skills: `product`, `delegate`, `shiploop`, `communicate`, `discussion`, `loopness-init`, `clearall`, `pane-position` and `pane-save-grid`.

### product: plan the work

- Use it for a feature, a fix or a change that touches 1 or more services. Work in 1 service with no effect on other services needs no full plan: the Architect sends it with `delegate`. It still needs a settled `scenarios.md`.
- The Architect finds the services, the dependencies and each change of shared data. It defines a contract before its use, for example a new endpoint.
- It asks you about each doubt. It does not guess.
- It writes `scenarios.md`: the rules, the Given / When / Then scenarios and the decisions. The request, a decision or your answer settles each scenario.
- It shows the plan with the full list of scenarios, and you approve it. Then it writes 1 task file for each service.
- [The loop](the-loop.md#scenarios-given--when--then) has the rules of a scenario.

### delegate: send the work

- It opens the pane of a service before the dispatch, and it sends `/teamwork tasks/<bundle>/` to each service with no question to you.
- After `DONE`, it opens a reviewer and sends `/codereview` to it. The review of 1 service alone is usually the better default: the reviews run at the same time.
- After `REVIEW COMPLETE`, it closes the reviewer. After `SHIP` with the ship way `person`, it sends `/clear` to the pane of each service of the review.
- It keeps the board current at each event. It adds a line to the loop log for a step that no command sees.
- It makes sure that each message arrived. It never presses Enter in the pane of an agent, and it never tells an agent to commit or push.

### shiploop: the ship loop

- It runs after `SHIP` when the ship way is `ask` or `auto` ([The project](project.md#the-ship-way)). With `ask`, it asks you 1 question for each service first.
- It sends `/shiploop tasks/<bundle>/` to the service, and waits for `PUSHED` and the line of the board.
- When each check passed, or the pull request has no check, it merges the pull request, and sends `/clear` to the service.
- When a check failed, it sends a fix task and a new review, then the ship dispatch again. After 3 failed rounds, it asks you.
- It never resolves a conflict, never merges in an other way and never starts a release.

### communicate: read the panes

- It reads the screen of an agent, with no change of the active pane.
- It finds the cause when a message did not arrive, and the folder of an agent.

### discussion: talk, change nothing

- Use it to talk about the project: a design decision, a trade-off, a question. The agent changes no file.
- The agent gives short answers with their reasons, and it says when it is not sure.
- The Architect and each service have this skill.

### loopness-init: the first-run setup

- It checks the project, then reads each repository and writes the facts of each service: the language, the check commands and the `local.md` files.
- For a language with no curated pack, it writes a language pack from a template.
- [The project](project.md#the-first-run-loopness-init) tells more.

### clearall, pane-position and pane-save-grid

- `clearall` sends `/clear` to each agent pane, and to the Architect last. It runs only when you type `/clearall`.
- `pane-position` swaps 2 panes or moves 1 pane. `pane-save-grid` saves the grid of the panes as the default of each new session.

## The skills of a service

Each service has these skills: `teamwork`, `development-workflow`, `language-pack` (when the service has one), `communicate`, `discussion`, `shiploop` and the 4 git skills.

### teamwork: work from the Architect

- A `/teamwork` message starts a dispatched session. The agent loads `development-workflow` first.
- It reads the task bundle: `CONTRACT.md`, `scenarios.md`, `.communication.md` and its task file.
- It plans, builds and reports `DONE` to the Architect. In a fix round, it reports `FIXED` to the reviewer.
- It changes no other service. It never sends work to a reviewer itself.

### development-workflow: plan, build test-first, document

This skill is the method for each change of code: a feature, a bug fix or a refactor, also a small change.

- **Phase 0, triage:** load the skills that apply, and always the `language-pack` of the service if it has one.
- **Phase 1, plan:** read the code first. Then write the plan: the files that change, the test cases, the order of the steps and the open questions.
- **Phase 2, build test-first:** write the test, see it fail, write the code, see it pass, then refactor. The first test of a bug fix reproduces the bug.
- **Phase 3, document:** update the documents of the repository for each area that changed.

The rules of a dispatched session (work from the Architect or from `codereview`):

- No person approves the plan. The agent writes it in `.communication.md` under `## Plan`, then builds at once. An open question stops the build: the agent reports `BLOCKED`.
- Git is read-only. The person commits. The 1 exception is the `shiploop` skill after a ship dispatch of the Architect.
- Before each `DONE` and `FIXED` report, the agent runs the checks of its change and the mutation check.
- The contract wins. If the agent finds that the contract is wrong, it reports the deviation, and the Architect changes the contract.

The rules of each change:

- 1 test or more for each scenario, with the scenario ID in the name of the test. The test checks each Then line.
- A low CRAP score for each changed function: tests for its branches. A function whose CC is above the limit gets no higher CC: the new logic goes into a new small function.
- 1 to 4 mutants for each changed function with logic, in a copy of the code. A test must catch each mutant.
- No internal name in a text that a person reads: no exception text, no internal host, no table name.
- 9 security rules. Each rule that the change touches gets a test. The rules are about HTML output, URLs from data, access control, input checks and error texts. They are also about webhooks, CSRF, CORS, cookies, secrets and audit events.

### language-pack: the rules of the language

- It has the check commands of the language and the test name of a scenario. It also has the tests of the change, the installed versions and the form of the mutation check.
- `loopness update` installs the curated pack of the language of the service. For a different language, `loopness-init` writes one. [Language packs](#language-packs) tells more.

### communicate: talk to the other agents

- It sends `DONE` to the Architect and `FIXED` to the reviewer, and it makes sure that each message arrived.
- It reads the pane of an other agent.

### shiploop: commit, push, pull request

- Only a ship dispatch of the Architect starts it. It is the only skill that writes git in a dispatched session.
- It runs the checks of the service, commits the work in 1 commit, pushes a feature branch and opens 1 pull request into the target branch. Then it reports `PUSHED` to the Architect.
- In a fix round, it commits on the same branch, and the pull request gets the new commit.
- It never merges, never deletes a branch and never makes a tag.
- `shiploop/local.md` can give the branch names and the checks before a commit of the repository.

### The git skills

The git skills work only when you ask in a standalone session. In a dispatched session, the agent never commits. The messages of the conversation set the mode: after `/clear`, the session is standalone, and you can type `/gitpush`.

- `gitpush`: commit on a feature branch, then a pull request into the integration branch and a merge. In the trunk flow, the pull request goes into the release branch.
- `gitbranchpush`: commit and push the branch, with no pull request.
- `gitpr`: release the integration branch with a version title. You confirm the title.
- `gitbranchpr`: release the current branch with a version title. You confirm the title.

## The skills of the reviewer

The reviewer has 2 skills: `codereview` and `communicate`.

### codereview: review a change

- Loopness selects solo mode or parts mode from the config and the size of the change. In solo mode, the lead reviewer starts the gate and does the 4 parts 1 at a time: correctness, scenarios, tests, and security and rules. In parts mode, the gate and 4 part sessions run at the same time.
- Plan verification comes first: the task file, the plan of the service and the diff must agree.
- Each finding has a severity: Critical, High, Medium, Low or Nitpick. A finding of Medium or higher goes to the service as a fix round. A Low finding goes with other fixes, or it stays in the review text. A Nitpick always stays in the review text.
- A list of what is not a finding keeps the noise low. Examples: a style preference, or a refactor of code that the change does not touch.
- A re-review checks only the earlier findings and the regressions of a fix.
- At the end, the reviewer reports `REVIEW COMPLETE` 1 time, with `SHIP` or `DO NOT SHIP`.
- [The code review](code-review.md) tells more.

### communicate: send the findings

- It sends each fix round to the service, and the verdict to the Architect.
- It reads the pane of an other agent.

## The skills of the optional packs

An optional pack adds skills to the Architect, and to the services of the pack. Each pack is off until you turn it on.

- `sentry-fix-issue`: the Architect reads a Sentry issue, finds the owner service and sends the fix through the loop. The service fixes its part.
- `langsmith-fix-error`: the same for a failed run of the AI agent of the project in LangSmith.
- `linear`: the Architect makes and changes the issues of a Linear team.
- `release-status`: the Architect lists the services with changes that wait for a release, and proposes the deploy order.
- [Optional packs](packs.md) tells how to turn a pack on.

## How the skills test the code

4 skills work together, so each rule of the plan has a test that can fail:

1. `product` gives each rule a scenario with concrete values. A bug fix gets a scenario that reproduces the bug.
2. `development-workflow` writes each test first and sees it fail. Each scenario gets 1 test or more, with the scenario ID in its name. Before each `DONE` and `FIXED` report, the agent runs the checks of its change and its mutants.
3. `language-pack` gives the test names, the test commands and the form of a mutant for the language.
4. `codereview` runs the full suite in the gate. The gate also gives the CRAP score of each changed function, and the tests part applies the CRAP rules. Its scenarios part checks that each test asserts the Then lines. It also runs the test of a bug on the old code, and there the test must fail. Its tests part checks the mutants of the service and adds 1 or 2 of its own.

## Instruction files

- The rules of each agent are in `AGENTS.md`. Loopness writes 1 marked block in the `AGENTS.md` of each agent folder: the Architect, `codereview` and each service. It changes only that block, so your own text before and after it stays.
- Claude Code reads `CLAUDE.md`, not `AGENTS.md`. So each agent folder also gets a `CLAUDE.md` with the 1 line `@AGENTS.md`. A `CLAUDE.md` with your text and no `AGENTS.md` becomes `AGENTS.md` (init shows the rename in its plan). With text in both files, Loopness changes neither, and it tells you to merge them.
- With a service at the project root (`path = "."`), Claude Code asks 1 time in each agent folder below it if it can load the `AGENTS.md` of the root: "Allow external CLAUDE.md file imports?".
- A format check that reads Markdown files also checks the files of Loopness: for example `prettier --check .`, or `ruff format` with the Python code blocks of Markdown. Then the CI of a repository fails after the commit of these files. `/loopness-init` finds such a check, and it proposes the ignore lines (`.claude/`, `AGENTS.md`, `CLAUDE.md`) for your yes.
- A service whose folder is missing for a time keeps its entries in the lock. A service that you remove keeps its `CLAUDE.md`, so Claude Code still reads its `AGENTS.md`.
- The blocks have the CLIs of the Loopness catalog only: git keeps the blocks, so a CLI of your local catalog does not go into them.
- The facts of your project are in files that your project owns: the service profile in `loopness.toml`, and a `local.md` next to a skill. `/loopness-init` writes their first version.

## The writing rule

The agents write in Simplified Technical English: short sentences, active voice, 1 word for 1 thing. init asks, and the default is on. `ste = true` in `[agents]` of `loopness.toml` puts the rules of Simplified Technical English into each block. `ste = false` removes them at the next `loopness update`.

## Language packs

Loopness finds the main language of each repository, and it installs a language pack for it. A language pack has the usual check commands, the test name of a scenario and the traps of that language.

- Python, TypeScript and JavaScript, Rust, Go and Java have a curated pack. For a different language, `/loopness-init` writes a pack from a template, and you read it.
- The language of a service is `language` in its table of `loopness.toml`. `init` finds it for a new service, and `service add` for the service that it adds, from the files of the folder.
- `loopness service set api --language rust` changes it, and `--language ""` removes it. A value that you set stays, also no language: `init` again does not change it.
- `loopness info` shows the key and the name, for example `language: rust (Rust)`. `loopness update` installs the language pack of that language as the skill `language-pack` of the service.

## The service profile

The commands of the checks of each service are in its table of `loopness.toml`. The agent runs them before each report, the review gate runs them, and `loopness info` shows them.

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

`loopness service set api --tests "cargo test" --lint "cargo clippy"` sets them. An empty value removes a command. Write the checks as a `[services.checks]` table, as above: `service set` and `init` refuse to change a table in 1 line, for example `checks = { lint = "cargo clippy" }`. The keys are `lint`, `format` (a check that changes no file), `types`, `tests` and `coverage`, and `coverage_report`: the file that the `coverage` command writes, from the folder where it runs. With `coverage` and `coverage_report`, the gate runs the `coverage` command in place of the `tests` command, so the suite runs 1 time, and the CRAP check reads the report.

Each command is a line for `sh -c`. The agent runs each check command through Loopness, in the place where the service runs its commands. Your CLI does not ask you before a run: Loopness gives it a rule that allows this Loopness command. So an agent can run each shell command with no question, not only the checks ([The commands with no question](clis.md#the-commands-with-no-question)).
