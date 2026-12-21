# The project

[← README](../../README.md)

A project is the folder that holds your repositories. A service is a repository, or a folder of a repository, that you add to the project. 1 repository can be the full project. Loopness keeps its own files in `.loopness/` in the project folder.

## Set up a project

[How to use Loopness](how-to-use.md) has this procedure step by step, for a new project and for code that you have.

```sh
cd ~/code/my-project        # the folder that holds your repositories
loopness init               # answer the questions; loopness makes .loopness/ here
loopness                    # start the session of the project
```

- `loopness init` runs 1 time for each project. It finds your tools, your git user, your GitHub account and its organizations, Docker and the installed AI agent CLIs.
- init asks its questions in a form: 1 question at a time, with a way back. Nothing changes before you say yes to the plan.
- init asks for your services. It can also make a new service with its git repository and its GitHub repository.
- init shows each missing tool with its install command, and it asks before it installs.
- `loopness doctor` checks your system, your tools, your git user, your GitHub account, Docker, the AI agent CLIs and the services of the project. It shows the install command of each missing tool. It changes nothing.

## The first run: `/loopness-init`

At the first run of a project, the Architect runs `/loopness-init`. It reads your repositories and tells you what it found.

- The Architect checks the project (`doctor`, `update`), then reads each repository. For each repository, it:
  - sets the language;
  - finds and tests the check commands;
  - lists the rules of the repository that are in conflict with the loop, and asks you about them;
  - writes the `local.md` files.
- At the end it records that it is complete, so the next session does not start it again. The mark is in `.loopness/state/`, which git does not keep: a new clone runs `/loopness-init` 1 time again, and it changes only what is missing or wrong.
- After `init`, `update` or `/loopness-init`, commit the new files of Loopness in each service repository: init and update name the services. These files alone do not stop the work: the Architect sends the task, and tells the agent that they are not part of it. Other uncommitted files stop a `/teamwork` dispatch. The board sees the commit of a `SHIP` task only in a clean folder.

## Try it on the sample project

To try Loopness on a small project first, make the sample project from a clone of the Loopness repository. It has 3 services in Rust, TypeScript and Python, and an agent for each of the 5 AI agent CLIs. `examples/sample/README.md` tells what it needs.

```sh
sh scripts/sample.sh ~/loopness-sample
cd ~/loopness-sample/sample && loopness
```

## The project folder

```
my-project/
  .loopness/
    loopness.toml        the project: services, git flow, the CLI and the model of each agent
    loopness.lock        the hash of each installed file, for updates
    the-architect/       the folder of the Architect: its rules, its skills, the task bundles, the board
    codereview/          the folder of the review agents: their rules, their skills, the reviews
    state/               the state of your sessions (git ignores it)
    works/               the state and the worktrees of your works (git ignores it)
  api/                   a service: its AGENTS.md block, its skills, its language pack
  web/                   a second service
```

- A service is a folder with code. It can be its own git repository, or a folder in a repository with more than 1 service.
- A task bundle is 1 folder in `the-architect/tasks/` for 1 piece of work: the scenarios, the contract, 1 task file for each service, and the log of the agents.
- `loopness update` brings the skills and the rules of a new Loopness version to your project. It never replaces a file that you changed: it shows the difference and asks. `loopness diff` shows the difference between each managed file that you changed and its managed version.
- `loopness service add|list|remove` changes the services of the project. After `loopness service add`, run `loopness update`: it installs the files of the new service.

## The git flow

init asks for your flow: 1 trunk branch, or an integration branch and a release branch. The git skills and the board use your branch names.

## The ship way

The key `ship` of `[git]` in `loopness.toml` tells who commits and merges the work after a review verdict `SHIP`:

```toml
[git]
flow = "trunk"
ship = "person"   # "person", "ask" or "auto". With no key: "person".
```

| Value | The way |
|---|---|
| `person` | You commit and merge. This is the default. |
| `ask` | After `SHIP`, the Architect asks you. A "yes" starts the ship loop for that task. |
| `auto` | After `SHIP`, the Architect starts the ship loop at once. |

`loopness init` asks for the way with the question `Who commits and merges after SHIP?`, directly after the questions of the git flow. The default is the value of `loopness.toml`, else `person`. An answers file gives it as `ship` in `[git]`. init writes the line `ship = "<value>"` in `[git]`, and it keeps your comment in the line.

`loopness --ship <person|ask|auto>` gives 1 session its own way, and `loopness.toml` does not change. It works at a start, at a restore, and with a session that runs. While the session runs, each loopness command of the project uses the value of the session. `loopness info` then shows 2 lines: `ship: <value of the session>` and `ship of loopness.toml: <value>`. A stop removes the value of the session: the next start with no `--ship` has the key of `loopness.toml`. Only you change the way: the Architect never runs `loopness --ship`.

The ship loop is: commit, pull request, GitHub checks, fix tasks, merge. It needs GitHub and `gh`. It does not run in a work, or for a service that shares its repository with an other service. It never makes a tag or a release. [The loop](the-loop.md#the-ship-loop) tells each step.

## Docker

Each service has an exec mode: `host`, `docker-exec` or `compose-run`. init finds a Dockerfile or a compose file and asks. If a service uses Docker, the agents run its commands in the container. If not, they run them on your computer. Loopness selects the correct place for each command.
