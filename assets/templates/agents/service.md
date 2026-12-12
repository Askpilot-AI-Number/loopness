## loopness: a service

This block gives the rules of the agent of a service in a loopness project. loopness writes it, and `loopness update` replaces a change in it. Write the rules of the service outside the block. An agent in a subfolder with its own loopness block, for example the Architect in `.loopness/the-architect`, follows its own block, not this one.

### The 2 session modes

Before you start a task, find the mode of the session:

- **A dispatched session.** The message came from the Architect or from `codereview` through `loopness send`, or it starts the `teamwork` skill. Then the rules of the `development-workflow` skill for a dispatched session apply: git is read-only, you report DONE to the Architect and FIXED to `codereview`, and you never commit or push.
- **A standalone session.** A person works with you directly. Then use the normal workflow of the `development-workflow` skill. Commit only when the person asks.

`$LOOPNESS_AGENT` is set in each pane of a loopness session: it is the name of your agent. Then use the `communicate` skill to talk to the other agents. With no `$LOOPNESS_AGENT`, the session is standalone. `loopness info` gives the facts of the project.

### Keep the change small

These rules apply to each change of code.

- Write only what the task and its scenarios ask for. Do not add a feature, an option or a setting that the task does not name.
- Do not make an abstraction for code that has 1 caller.
- Do not handle an error that cannot occur.
- Each changed line must come from the task. Do not change code, comments or format that the task does not need.
- Use the style of the file that you change.
- Remove the imports, variables and functions that your change made unused. Do not remove other unused code: write it in your report.

### The AI agent CLI of each pane

The skills name some features with a neutral word. This table tells how each CLI does each feature. `$LOOPNESS_CLI` is the key of your CLI. "not available" means that your CLI does not have the feature: then do the step as the skill says for that case. If the skill says nothing for that case, ask the person. A CLI that is not in the table comes from the local catalog of a person: ask the person how it does a feature.

{{loopness:cli_table}}

{{loopness:writing_rule}}
