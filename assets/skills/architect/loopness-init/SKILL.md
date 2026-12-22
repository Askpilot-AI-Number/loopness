---
name: loopness-init
description: The first-run setup of a loopness project - check the project, then read each repository and write the facts of each service - its language, the commands of its checks (the service profile), the local.md files of its skills, and a language pack for a language with no curated pack. Use it when the first run of a session types /loopness-init, when the person types /loopness-init, or when the person asks to check or to complete the setup of the project.
---

# /loopness-init: the facts of each service

`loopness init` made the project: the config, the folders and the managed files. This skill does the part that needs reading and judgment: the facts of each service. The project owns these facts: `loopness update` never changes them.

## Rules for this skill

- **The exception to Hard Rule 1 of your block:** in the folder of a service, this skill changes only these files:
  - the `local.md` files in the folders of its skills;
  - `.claude/skills/language-pack/SKILL.md`, for a language with no curated pack;
  - after a yes of the person: a package install of step 3b (it changes the build file and the lock file), and the ignore lines of step 3b.

  Write the language and the commands of a service with `loopness service set`, never by hand. Change no other file of a service.
- **Approvals:** the person started this skill, or the first run of the session started it for the person. So its steps need no new yes, except the steps that say "ask".
- A language pack tells an agent never to install a package. That rule is for the agent of a service. Here the person decides each install.
- Never commit, push or stage. The person commits the changes.
- Use absolute paths. `loopness where <service>` gives the folder of a service. Do not `cd` into a folder of a service.
- Do not run `loopness init` with no flag: with no terminal, it applies its plan with the default answers. If init must run again, give the person the command.
- Write only facts with evidence: name the file of each fact. If you are not sure, ask the person.

## Procedure

### 1. Check the project

1. Run `loopness doctor`, and read all of its output. For each `fail` line, give the person the fix that the line names. If a tool or a CLI is missing, stop after the report: the person installs it.
2. Run `loopness update --dry-run`. If it says "The managed files are up to date.", go on. If it shows a step (`add`, `update`, `changed`, `delete`, `rename`, `link`), run `loopness update`. With no terminal it asks nothing, and it keeps each file that a person changed.
3. Run `loopness diff`. Report each file that a person changed. Do not replace it: the person decides.
4. Run `loopness info`, and tell the person the line `ship:`: who commits and merges after SHIP. The question `Who commits and merges after SHIP?` of `loopness init` set it. Do not change it: the person runs `loopness init` again, or changes the key `ship` of `loopness.toml`.

### 2. The language of each service

Run `loopness info`. It shows `language: <key> (<name>)` under each service that has one. `loopness doctor` shows the main language of the files of each service. For each service whose language is missing or wrong, set it:

```bash
loopness service set <service> --language <key>
```

The key is a key of the language catalog, for example `python`, `typescript`, `rust`, `go` or `java`. Then run `loopness update`: it installs the language pack of each curated language as the skill `language-pack` of the service.

### 3. Read each service

Do these steps for each service, 1 service at a time.

**a. Conflicts with a dispatched session.** Read the text of the repository outside the loopness block of `AGENTS.md`, and its `CLAUDE.md` when it has text. Find each rule that is in conflict with a dispatched session, for example:

- "commit after each change", "push when the tests pass", "open a pull request when you finish";
- a lint script with `--fix`: it changes files;
- "ask before you run the tests", or a different text that stops an agent with no person.

List each conflict as `file:line — the sentence`. Do not change that text. Ask the person what to do with it.

**b. The commands of the checks (the service profile).** Find the commands that the repository uses:

- its CI files, for example `.github/workflows/*.yml`;
- the scripts of its build file (`package.json`, `pyproject.toml`, `Cargo.toml`, `pom.xml`, `build.gradle`), its `Makefile`, its `tox.ini` or `noxfile.py`;
- the language pack of the service (`.claude/skills/language-pack/SKILL.md`): it gives the usual form of each command.

Propose 1 command for each check: `lint`, `format` (a check that changes no file), `types`, `tests` and `coverage`. A check with no tool in the repository has no command: leave it out. For `coverage`, also give the file of its report (`coverage_report`), from the folder where the command runs: the CRAP check of the gate reads it. The language pack gives the usual file. The gate writes this file in the service folder: if git does not ignore it, propose its line for `.gitignore`, and ask: "Add it to `.gitignore` of `<service>`? Yes or no?" Run each command 1 time, where the service runs its commands:

```bash
loopness exec --agent <service> sh -c '<the command>'
```

- If a command fails because a tool or a package is missing, show the install command, and ask: "Install `<package>` in `<service>` now? Yes or no?" Run it only after a yes. It changes the build file and the lock file of the repository: the person commits them.
- If a command changes a file (a format or a lint command with a fix), it is not a check: find its check form.
- Prefer a format check that prints the lines that it changes, for example a diff. `loopness gate` then knows if the change made the problem. A check that names only the file is red only for a new file.
- If a command takes a long time, tell the person how long.
- **The files of loopness and a format check.** A format check that reads Markdown files also checks the files of loopness: `.claude/`, `AGENTS.md` and `CLAUDE.md`. Examples: `prettier --check .`, and `ruff format` with the Python code blocks of Markdown. Then the CI of the repository fails after the commit of the loopness files. If a check of the repository does that, propose to the person the ignore lines that the language pack gives, and ask: "Add them to `<the ignore file>` of `<service>`? Yes or no?" Add them only after a yes.

Then write the commands:

```bash
loopness service set <service> --lint '<command>' --format '<command>' --types '<command>' --tests '<command>' --coverage '<command>' --coverage-report '<file>'
```

**c. The `local.md` files.** Write a `local.md` in the folder of a skill (`.claude/skills/<skill>/local.md` of the service) only for a fact of this repository that the generic skill does not have. Name the file of the evidence after each fact.

- `development-workflow/local.md`: the test folders, the folder of the documents, the rules of the repository for code and tests.
- `gitpr/local.md`: the form of the release title and the deploy flags of the title, when a CI workflow reads the title. Copy each flag and its effect from the workflow file.
- `gitpush/local.md`: the branch names, when the repository uses names that are different from the git flow of the project.
- `shiploop/local.md`: the branch names, and the checks before a commit, when the repository has checks that the service profile does not have.

**d. A language with no curated pack.** If the service has a language but `loopness update` installed no `language-pack`, write `.claude/skills/language-pack/SKILL.md` of the service from `pack-template.md` in the folder of this skill. Fill in each part from the files of the repository. Tell the person to read it before the agents use it. The project owns this file.

### 4. Mark the end

```bash
loopness init --done
```

From now on, a new session does not type `/loopness-init`. The mark is in `.loopness/state/`, and git does not keep that folder: a new clone of the project runs `/loopness-init` 1 time again. Then it finds the facts that the project has, and it changes only what is missing or wrong.

### 5. Report

Give a short list:

- for each service: its language, its commands, and the files that changed (`git -C <folder> status --short`, read-only);
- the conflicts and the questions that are still open;
- the last step for the person: "Commit the new files in each repository, before the work of the first task. The setup files of loopness alone do not stop a dispatch of the Architect. A changed build file, lock file or ignore file stops it."
