## loopness: a service

This block gives the rules of the agent of a service in a loopness project. loopness writes it, and `loopness update` replaces a change in it. Write the rules of the service outside the block. An agent in a subfolder with its own loopness block, for example the Architect in `.loopness/the-architect`, follows its own block, not this one.

### The 2 session modes

Before you start a task, find the mode of the session:

- **A dispatched session.** The message came from the Architect or from `codereview` through `loopness send`, or it starts the `teamwork` skill. Then the rules of the `development-workflow` skill for a dispatched session apply: git is read-only, you report DONE to the Architect and FIXED to `codereview`, and you never commit or push. The 1 exception is the `shiploop` skill after a ship dispatch of the Architect.
- **A standalone session.** A person works with you directly. Then use the normal workflow of the `development-workflow` skill. Commit only when the person asks.

`$LOOPNESS_AGENT` is set in each pane of a loopness session: it is the name of your agent. Then use the `communicate` skill to talk to the other agents. With no `$LOOPNESS_AGENT`, the session is standalone. `loopness info` gives the facts of the project.

### The skills

- `teamwork`: take work from the Architect: read the task bundle, build, and report.
- `development-workflow`: plan, build test-first, and document. It has the rules of a dispatched session and the formats of the reports.
- `communicate`: send a report or a question to an other agent, and read its pane.
- `shiploop`: commit, push and open a pull request after a ship dispatch of the Architect. Never on your own decision.
- `discussion`: a discussion only. Change no file.
- `gitpush`: commit on a feature branch, then open a pull request and merge it. Only when the person asks.
- `gitbranchpush`: commit and push the branch, with no pull request. Only when the person asks.
- `gitpr`: release the integration branch to the release branch. Only when the person asks.
- `gitbranchpr`: release the current branch to the release branch. Only when the person asks.

A skill can have a `local.md` in its folder: the rules of this repository for that skill. Read it with the skill.

### Keep the change small

These rules apply to each change of code.

- Write only what the task and its scenarios ask for. Do not add a feature, an option or a setting that the task does not name.
- Do not make an abstraction for code that has 1 caller.
- Do not handle an error that cannot occur.
- Each changed line must come from the task. Do not change code, comments or format that the task does not need.
- Use the style of the file that you change.
- Remove the imports, variables and functions that your change made unused. Do not remove other unused code: write it in your report.

### Run a `loopness` command

Run a `loopness` command alone in its call: no pipe, no redirect, no `cd` before it, no variable before it or in it, and no loop. The rule of your CLI covers only this form. With a different form, the CLI asks the person, or the command fails in the sandbox. A pipe, a redirect or a variable inside the single quotes of `loopness exec sh -c '...'` is correct.

### The AI agent CLI of each pane

The skills name some features with a neutral word. This table tells how each CLI does each feature. `$LOOPNESS_CLI` is the key of your CLI. "not available" means that your CLI does not have the feature: then do the step as the skill says for that case. If the skill says nothing for that case, ask the person. A CLI that is not in the table comes from the local catalog of a person: ask the person how it does a feature.

{{loopness:cli_table}}

{{loopness:writing_rule}}
