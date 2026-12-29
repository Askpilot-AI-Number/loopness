---
name: communicate
description: Read and check the panes of the other agents in the loopness session. Read the screen of an agent with loopness capture, go to its pane with loopness focus, find your own agent name, and find the cause when a message did not arrive. Use it to check on an agent (does api still work, is it stuck, why did my message not arrive) or to look at the session. To send work, use the delegate skill.
---

# communicate: read the panes of the agents

You are 1 of the agents in 1 loopness session. Each agent has 1 pane, 1 folder and 1 name. This skill is the read direction: see what the other agents do, find them, and find the cause when a message did not arrive.

**To send work, use the `delegate` skill.** It has `loopness send`, `loopness broadcast` and the rules of each message.

## When this skill applies

- Read what an agent did, with no change of the active pane.
- Wait for an answer after a dispatch.
- Find the cause when a message did not arrive.
- Find the folder of an agent, or the agent of a folder.

## The commands

| Command | What it does | Reads the pane | Types into the pane |
|---|---|---|---|
| `loopness capture <agent> [lines]` | Prints the last lines of the pane (default 200). | yes | no |
| `loopness focus <agent>` | Makes the pane of the agent the active pane. | no | no |
| `loopness pane list` | Each agent, its pane, its CLI and its state. | no | no |
| `loopness info` | The services of the project and their folders. | no | no |
| `loopness where <agent>` | The folder of 1 agent. | no | no |
| `loopness send <agent> <text>` | Types the text and Enter into 1 pane. | no | yes (`delegate`) |
| `loopness broadcast <text>` | The same, into each agent pane except your own. | no | yes (`delegate`) |

The name of an agent is `architect`, the name of a service, or the name of a reviewer pane (`codereview-<service>`). Use the exact name.

## Who you are

Each pane has 2 environment variables:

```
$LOOPNESS_AGENT   # your agent name, for example "architect" or "api"
$LOOPNESS_CLI     # the key of your AI agent CLI, for example "claude"
```

Use them to:

- not send a message to yourself;
- sign a message, so the recipient knows the sender: `loopness send api "[architect] the contract is ready"`;
- find your own folder: `loopness where architect`.

Write the name itself, not `$LOOPNESS_AGENT`: with a variable in the command, the CLI can ask the person, or the command can fail in the sandbox.

## What arrives in a pane

`loopness send` types the text into the pane of the recipient, then presses Enter. Then it reads the screen, and it makes sure that the CLI took the message.

- When an AI agent CLI runs in the pane, the text becomes the next prompt of that agent.
- When the CLI of a pane ended, `send` types nothing and gives the exit code 6. `loopness pane open <agent>` starts it again.

### Your own pane gets the reports

An agent sends DONE or REVIEW COMPLETE into your pane. While a dialog of your CLI is open (for example its question tool), `loopness send` types nothing into your pane: the sender gets the exit code 4, and it must send the report again later.

- While agents work and can report, ask the person in plain text. Do not use the question tool of your CLI.

### Text only, no keys

`loopness send` types its text as text: a word such as `Escape` or `C-c` arrives as that word, with Enter after it. It presses no other key. So it cannot close a dialog or stop a running turn in a pane. Tell the person: the person does it in that pane.

## Read the pane of an agent

`loopness capture` only reads. It types nothing. Use it as much as you need.

```bash
loopness capture api          # the last 200 lines
loopness capture api 50       # the last 50 lines
```

Usual uses:

- **Wait for an answer.** After `loopness send api "..."`, wait some seconds, then `loopness capture api 80`. Do not run it in a fast loop: the agent needs time to think.
- **A check before a send.** `loopness capture <agent> 10` shows the state of the pane: an idle input line, a running turn, or a dialog.
- **A fault.** If the person says that an agent is broken, `loopness capture <agent> 200` shows the newest error.

An exit code 0 of `send` with "the screen shows no input line of its CLI" does not prove the delivery. Always look at the pane: a message with this result can be lost.

## The session

- The session has the name of the project.
- The panes are in 1 window, in columns. The board is a side pane at the right of the Architect pane. Always find a pane by its agent name, never by its number: the numbers change.
- Each pane has the agent name in its tmux options. `loopness send`, `capture` and `focus` find the pane with it.
- The title line of each pane shows its title, its model and its effort, and the buttons. A person can close, minimize, zoom and move a pane with them.
- A pane whose CLI ended stays open, with its last screen. A missing pane was never opened, or a person closed it.
- `loopness pane open <agent>` opens a missing pane and starts its CLI. Do not make a pane with tmux yourself, and do not type a start command into a pane.

## Usual patterns

### Check a long task with no interruption

```bash
loopness capture api 50
```

If the last lines show work, leave the agent alone. If they show an input line that waits, then consider `loopness send`.

### Do not send a message to yourself

`loopness send architect "hi"` types into your own pane: the text becomes a new prompt to yourself. Your own name is `architect`. Send only to a different name:

```bash
loopness send <agent> "<message>"
```

## Failures and their causes

| What you see | The usual cause | What to do |
|---|---|---|
| `send` gives 2 and "`<agent>` has no pane" | A wrong name, or the pane is not open | Check `loopness pane list`. Open the pane with `loopness pane open <agent>`. |
| A message went, but the agent does not answer | The agent works, or a dialog waits for a person | `loopness capture <agent> 50`. If a dialog waits, tell the person. Never send `Enter`. |
| `send` gives 4 | A dialog, a question of the CLI, or text in the input line | Do not press a key. Tell the person. |
| `send` gives 3, and the agent works | The CLI put the message in its queue | `loopness capture <agent> 30`. Your text in the transcript and an empty input line: the CLI took it. |
| `send` gives 6 | The CLI of the pane ended | `loopness pane open <agent>` starts it again. |
| The screen shows an old output that does not change | The CLI ended, and the pane shows its last screen | Tell the person. The pane needs a new start. |

## The short model

2 directions, 2 skills:

- **capture and focus**: get text from a pane, or go to it. This skill.
- **send and broadcast**: put text into a pane. The `delegate` skill.

`capture` changes nothing. Use it before a dispatch when you do not know the state of a pane, and after a dispatch to read the answer.
