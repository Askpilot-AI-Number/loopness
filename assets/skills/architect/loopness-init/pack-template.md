---
name: language-pack
description: The rules and the commands of <LANGUAGE> for this service - the usual check commands, the test name of a scenario, the tests of the change, the installed versions, and the mutation check. Load it with development-workflow for each code change of this service.
---

# Language pack: <LANGUAGE>

<!-- /loopness-init wrote this pack from the template of loopness, for a language with no curated pack. The project owns it: loopness update does not change it. A person reads it before the agents use it. Remove this comment after the check. -->

This pack gives the usual form of each command of <LANGUAGE>. The repository decides: use the commands of its CI, its scripts and its Makefile first. `loopness info` gives the commands of the service profile, and they win over this pack. Run each command with `loopness exec sh -c '<command>'` (the `development-workflow` skill).

## The checks

| Check | The usual command | Note |
|---|---|---|
| `lint` | <the lint command, or "none"> | <a flag that changes files, and how to avoid it> |
| `format` | <the format check: it changes no file> | <the command that rewrites files: it is not a check> |
| `types` | <the type check or the compiler, or "none"> | |
| `tests` | <the test command> | |
| `coverage` | <the test command with the coverage report, with the branches when the tool has them> | <the tool, the file and the format of the report. The file is the `coverage_report` of the profile. The CRAP check reads LCOV, Cobertura XML, JaCoCo XML and the Go profile.> |

- Never install a package or a tool. If a check needs one, give the command to the person.

## The test name of a scenario

<The rule of the language for a test name, with the ID of the scenario in lower case at the start, and 1 short example. The test checks each Then line.>

## The tests of the change

- 1 file: <the command>.
- The tests of a scenario: <the command with a name filter>.

## The installed version

- <The lock file of the language, and the command that prints the resolved version of a package.>

## The mutation check

- <The folders that the copy does not need, for example a build folder, and the `tar --exclude` form.>
- Change 1 line with `perl -pi -e 's/old/new/' <file>`. First check that the old text is in the file: `grep -q 'old' <file> &&`.

## The traps

- <Each trap of the tools of this language that the repository shows: a watch mode, a check that changes files, a command that downloads a package.>
