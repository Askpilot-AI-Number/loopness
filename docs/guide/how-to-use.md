# How to use Loopness

[← README](../../README.md)

Each part below is a full procedure. Go to the part for your case:

| Your case | Go to |
|---|---|
| You installed Loopness a moment ago. | [Before your first project](#before-your-first-project) |
| You have an idea, and no code. | [Start a completely new project](#start-a-completely-new-project) |
| You have 1 or more repositories with code. | [Add Loopness to code that you have](#add-loopness-to-code-that-you-have) |
| You worked on the project before. | [Continue your project](#continue-your-project) |
| The session runs, and you want a change in your code. | [Make a change](#make-a-change) |
| You want to work on 2 tasks at the same time. | [Work on more tasks at the same time](#work-on-more-tasks-at-the-same-time) |
| The project gets 1 more service. | [Add a service](#add-a-service) |
| You change to a different computer. | [Open the project on a different computer](#open-the-project-on-a-different-computer) |
| A new version of Loopness is out. | [Update Loopness](#update-loopness) |
| Something does not work. | [When something does not work](#when-something-does-not-work) |

3 words help you to read this page:

- **The project** is the folder that holds your repositories. 1 repository can be the full project.
- **A service** is a repository, or a folder of a repository, that you add to the project. Each service gets its own agent.
- **The Architect** is the agent that you talk with. It sends the work to the agents of the services.

## Before your first project

Do this 1 time on each computer.

1. Install Loopness: [Install](install.md) has the command. Then open a new terminal window.
2. Check your computer:

   ```sh
   loopness doctor
   ```

   A red `✗` is a problem, and its line shows the fix. A yellow `•` is a note: Loopness also works without that tool.
3. Start your AI agent CLI 1 time, for example `claude`, and sign in. Then close it.

To try Loopness on a small project first, use [the sample project](project.md#try-it-on-the-sample-project).

## Start a completely new project

You have no code. Loopness makes the folders and the git repositories.

1. Make the folder of the project, and go to it:

   ```sh
   mkdir -p ~/code/my-project
   cd ~/code/my-project
   ```

2. Set up the project:

   ```sh
   loopness init
   ```

   init asks 1 question at a time. The arrows or a number select an answer, and Enter records it. `←` goes back, and Ctrl-C stops init with no change. These 4 questions are important:

   | Question | Your answer |
   |---|---|
   | Git flow | `Trunk` for 1 branch (`main`). `Integration` for an integration branch and a release branch. |
   | Ship way | `Who commits and merges after SHIP?` `person`: you commit and merge. `ask`: the Architect asks you after each `SHIP`. `auto`: the agents commit and merge through a pull request. [The ship way](project.md#the-ship-way) tells more. |
   | New services | The name of your first service, for example `api`, then Enter. Give the next name in the same way. Enter in the empty field goes on. |
   | `Apply this plan?` | Read the plan, then push Enter. Before this answer, init changes nothing in your project. |

   The last page of the form shows all your answers. For each new service, init makes a folder with a git repository. If the GitHub CLI is signed in, init can also make the repositories on GitHub. It asks for each service: no, private or public.
3. Make the first commit of each service. Then the files of Loopness have their own commit, before the first code. These files alone do not stop the first task, but other uncommitted files do.

   ```sh
   cd api
   git add -A
   git commit -m "Add the Loopness files"
   cd ..
   ```

4. Start the session:

   ```sh
   loopness
   ```

   The Architect is at the left, with the board next to it. If its CLI asks a question, for example whether you trust the folder, answer it.
5. Wait for the Architect. At the first start, it runs `/loopness-init`: it checks the project and tells you what it found. Answer its questions.
6. Tell the Architect what you want to build. For example: "I want a web shop for bicycles. Start with the list of the products in `api`." Then go on with [Make a change](#make-a-change).
7. After the first code is committed, type `/loopness-init` in the Architect pane 1 more time (in Codex: `$loopness-init`). Now the services have code, so the Architect can set their language and their check commands. Commit the new files of each service.

## Add Loopness to code that you have

Loopness changes no code of yours. It adds its own files, and `init` shows the list before it writes.

1. Go to the folder of the project:
   - **1 repository:** go to the folder of the repository.
   - **More repositories:** go to the folder that holds them. init finds each repository directly in that folder.

   ```sh
   cd ~/code/my-project
   ```

2. Commit or stash your open changes in each repository.
3. Set up the project:

   ```sh
   loopness init
   ```

   The question "Services" shows the folders that init found, and each one has a mark. Space takes a mark away, and Enter goes on. For the other questions, push Enter to take the selected answer.
4. Commit the new files in the repository of each service. With more repositories, do this in each one:

   ```sh
   git add .claude AGENTS.md CLAUDE.md
   git commit -m "Add the Loopness files"
   ```

   If the project is 1 repository, add `.loopness` too: `git add .loopness .claude AGENTS.md CLAUDE.md`.
5. Start the session:

   ```sh
   loopness
   ```

6. Wait for the Architect. At the first start, it runs `/loopness-init`: it reads each repository, and finds the language and the check commands. It asks you about rules that are in conflict with the loop.
7. Commit the files that `/loopness-init` changed. Then go on with [Make a change](#make-a-change).

**Your own `CLAUDE.md`:** init moves its text into `AGENTS.md`, and adds the block of Loopness below it. `CLAUDE.md` then has 1 line that loads `AGENTS.md`. So each AI agent CLI reads your rules.

## Continue your project

```sh
cd ~/code/my-project
loopness
```

`loopness` finds out what to do:

- **The session runs:** you see it again, with each pane as you left it.
- **The session does not run**, for example after a stop or a restart of the computer: Loopness restores the session. Each pane comes back at its place, and each agent continues its conversation of before. When agents worked at the stop, the Architect gets a message, and it continues the loop. Your code, the board, the plans and the reviews are there too.
- **You want a clean start:** `loopness --new` starts a new session with only the Architect and the board. The agents start with a new conversation, so tell the Architect what to continue. For example: "Continue with task B3 of the board."

From a different folder, use the name of the project. `loopness projects` shows your projects.

```sh
loopness --project my-project
```

**Leave the session:** push `Ctrl-b`, then `d`, or close the terminal window. The agents go on with their work. If your `~/.tmux.conf` has a different prefix key, use that key.

**Stop the session:** `loopness --stop` in the folder of the project. It stops each agent. Your files stay.

## Make a change

You do 4 things. The agents do the rest.

1. **Tell the Architect what you want**, in its pane. It asks you about each doubt.
2. **Read the plan and approve it.** The plan has the scenarios: examples of the new behavior. Say what is wrong, or say yes.
3. **Look at the board.** The Architect opens a pane for each service, and the agents build, test and review. If the cell of an agent turns red, the agent waits for you: click it, and answer in its pane.
4. **Look at the result and commit it.** The Architect tells you when a task is `SHIP`: the review has no open finding. An agent never commits this work, so you do it:

   ```sh
   cd api
   git diff
   git add -A
   git commit -m "Add the list of the products"
   ```

   The board sees the commit, and marks the task as done.

   With the ship way `ask` or `auto`, the agents do this step: the service opens a pull request, and the Architect merges it after the checks of GitHub. With `ask`, you say yes first. [The project](project.md#the-ship-way) tells how to set the way.

[The loop](the-loop.md) explains each step, and [The board](board.md) explains each click.

## Work on more tasks at the same time

A work is a second session of the same project, for 1 task. Its agents use their own copy of the code (a git worktree), on their own branch. So the 2 tasks do not disturb each other.

```sh
loopness --work add-login            # start the work, or continue it
loopness work list                   # show each work
loopness --work add-login --stop     # stop its session; the code stays
loopness --work add-login --close    # the task is complete and pushed: remove the copy
```

Make your changes in the work as in [Make a change](#make-a-change). Commit and push the branch `work/add-login`, and merge it as each other branch. `--close` deletes nothing that is not committed or not pushed. [Works](works.md) has the details.

## Add a service

1. Put the new repository into the folder of the project: clone it, or make a folder and run `git init` in it.
2. In the folder of the project, add it and install its files:

   ```sh
   loopness service add worker
   loopness update
   ```

3. Commit the new files in the repository of the service.
4. Type `/loopness-init` in the Architect pane (in Codex: `$loopness-init`). The Architect sets the language and the check commands of the new service.

A session that runs needs no restart: the board shows the new service after some seconds. Click it to open its pane.

## Open the project on a different computer

1. Do [Before your first project](#before-your-first-project) on the new computer.
2. Get the code:
   - **1 repository:** clone it. It has the folder `.loopness/`.
   - **More repositories:** clone each one into 1 folder. Copy the folder `.loopness/` from the old computer into that folder.
3. Run `init` in the folder of the project. It makes the links of Loopness, and adds the project to your list:

   ```sh
   loopness init
   ```

   init shows the answers that the project has. Push Enter for each one.
4. Start the session with `loopness`. In a clone, the Architect runs `/loopness-init` 1 more time, and changes only what is missing.

Git does not keep the board and the loop log: they are in `.loopness/state/`.

## Update Loopness

1. Install the newest version:

   ```sh
   loopness self-update
   ```

2. In the folder of each project, bring the new skills and rules to the project:

   ```sh
   loopness update
   ```

   If you changed a file of Loopness, `update` asks what to do with it.
3. Commit the changed files in each service.
4. Stop each session that runs with `loopness --stop`, and start it again with `loopness`. The agents read the new rules at their start. In a session from before the update, the buttons of the title lines and the board can stop working: that session starts the new program in the old way.

The last row of the board turns red when a new version is out. The next start of a session with `loopness` also offers the new version: with `y`, it does step 1 for you ([The update offer](session.md#the-update-offer)).

## When something does not work

Run `loopness doctor` in the folder of the project first. It checks the tools and the project, and it changes nothing.

| What you see | What to do |
|---|---|
| `loopness: command not found` | Open a new terminal window. The installer changed the `PATH` of new windows only. |
| `no project: no .loopness/loopness.toml in …` | Go to the folder of the project, or use `loopness --project NAME`. For a new project, run `loopness init`. |
| `` `api` has 3 uncommitted files `` | The agent gets no task before you commit, or stash, the files in the folder of `api`. If all of them are setup files of Loopness, do nothing: the Architect sends the task again itself. |
| The cell of an agent is red in the board. | The agent waits for you. Click its row, and answer in its pane. |
| The pane of a service is not there. | Click the service in the board, or tell the Architect to open it. |
| You closed the board. | Tell the Architect to open the board. |
| The title lines have no buttons. | The buttons need tmux 3.7 or newer. With an older tmux, tell the Architect to close, minimize, zoom or move a pane. |
| The agents do not know the last change of the rules. | Run `loopness update`, then stop the session and start it again. |

To remove Loopness, see [Uninstall](install.md#uninstall).
