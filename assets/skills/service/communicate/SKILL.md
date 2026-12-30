---
name: communicate
description: How to talk to the other agents of the loopness session - send 1 message or a report with loopness send, send 1 message to all agents with loopness broadcast, and read the pane of an agent with loopness capture. Use it when you must send a report, a question or a message to an other agent, or look at what an other agent does. Examples - "send DONE to the Architect", "send FIXED to codereview", "ask the Architect", "what does web do now".
---

# communicate: messages between the agents

You are 1 of the agents of 1 loopness session. Each agent has 1 pane, 1 folder and 1 name. `$LOOPNESS_AGENT` is your name: the name of your service. This skill tells how to talk to the other agents.

**`teamwork` is a different skill.** `teamwork` is the content of the work: the task files, `.communication.md`, and who gives the orders. `communicate` is the transport: how a text goes from your pane to an other pane.

## When to use this skill

- Send a message, a report or a question to 1 agent.
- Send the same message to all the agents.
- Read what an other agent did, with no change to its pane.
- Find the folder of an agent.

## The commands

| Command | What it does | Reads a pane | Types into a pane |
|---|---|---|---|
| `loopness send <agent> <text>` | Types the text and Enter into the pane of the agent, and makes sure that its CLI took it. | no | yes (1 pane) |
| `loopness broadcast <text>` | The same, into each agent pane except your own. | no | yes (each pane) |
| `loopness capture <agent> [lines]` | Prints the last lines of the pane (default 200). | yes | no |
| `loopness pane list` | Each agent, its pane, its CLI and its state. | no | no |
| `loopness info` | The services of the project, their folders and the commands of their checks. | no | no |
| `loopness where <agent>` | The folder of 1 agent. | no | no |

The name of an agent is `architect`, `codereview`, or the name of a service. Use the exact name. The Architect sends work and gets the DONE reports. `codereview` sends review findings and gets the FIXED reports.

`codereview` is the reviewer of your service. Its pane has its own name, usually `codereview-<your service>`: `loopness pane list` shows it. `loopness send codereview` gives your message to that pane. The other commands, for example `capture`, need the name of the pane.

## Who you are

Each pane of the session has 2 environment variables:

```
$LOOPNESS_AGENT   # your agent name: the name of your service
$LOOPNESS_CLI     # the key of your AI agent CLI
```

- Do not send a message to yourself.
- Sign your messages, so the recipient knows the sender: `loopness send architect "[<your agent name>] Which task bundle is this work in?"`. Write the name itself, not `$LOOPNESS_AGENT`: with a variable in the command, the CLI can ask the person, or the command can fail in the sandbox.
- `loopness where <your agent name>` gives your folder.

If `$LOOPNESS_AGENT` has no value, this session is not in a loopness session. Then no agent can send work to you, and you send no message.

## Send 1 message

```bash
loopness send architect "[<your agent name>] Which task bundle is this work in?"
loopness send codereview "[<your agent name>] I have a question about finding F3. Details in .communication.md."
```

`loopness send` types your text into the pane of the recipient as 1 paste, then it presses Enter. Then it reads the screen, and it makes sure that the CLI took the message. Your text becomes the next prompt of that agent: write it as a message to a colleague, with full sentences, the context first and the question last.

`loopness send` types text only. A word such as `Escape` or `C-c` arrives as that word: it presses no key. So it cannot close a dialog or stop a turn in a pane. Tell the person: the person does it in that pane.

**Warning: in double quotes, the shell changes some text before `loopness send` gets it.** It runs the text between 2 backticks as a command, and it expands `$(`, `${` and `$`. The changed part arrives empty, and `send` still gives 0. Put a text with a backtick or a `$` in single quotes, or write it with no backtick. In single quotes, an apostrophe ends the text.

### The exit codes of loopness send

| Exit code | Meaning | What to do |
|---|---|---|
| 0 | The CLI took the message. A note "needed N Enter presses" is not a problem. | Nothing. |
| 0, with "the screen shows no input line of its CLI" | `send` could not check the delivery. | Run `loopness capture <agent> 30`, and look. |
| 2 | An error, for example the agent has no pane. | Read the message. Tell the person when the pane of the recipient is missing. |
| 3 | The text is still in the input line, or a dialog came after the text: `send` pressed no Enter in it. | Run `loopness capture <agent> 30`. If your text is in the transcript and the input line is empty, the CLI took it: do nothing. If the text is still in the input line, tell the person. If the pane shows a dialog, press no key, and tell the person. |
| 4 | Nothing typed: the pane shows a dialog or a question, or its input line has text. | Do not press a key in that pane. Send the message again later. If it stays, tell the person. |
| 6 | Nothing typed: the CLI of the pane ended. | Tell the person. |

**Never press Enter in the pane of an other agent.** If a dialog shows, an Enter answers it for that agent, and it can approve a command.

## Read the pane of an other agent

`loopness capture` only reads. It types nothing. Use it as much as you need.

```bash
loopness capture architect        # the last 200 lines
loopness capture codereview-api 50    # the last 50 lines of the reviewer of api
```

- **Wait for an answer.** An answer of an agent usually comes into your pane as a new message. If you must look, wait some seconds, then run `loopness capture <agent> 80`. Do not run it in a fast loop: the agent needs time to think.
- **Look before you send.** `loopness capture <agent> 10` shows the state of the pane: an input line that waits, a running turn, or a dialog.

## Broadcast: be careful

`loopness broadcast` sends to each agent pane except your own. An agent of a service almost never has a cause to broadcast.

- A broadcast is correct for a message about the full project, for example "The shared database restarted. Expect connection errors for 30 seconds."
- A broadcast is not correct for a question: each agent then answers. Send the question to 1 agent.
- Never broadcast a destructive command (`rm`, `kill`, `reset`, `--force`): you cannot undo a broadcast.
- Sign a broadcast.

## The session

- The panes are in 1 window, in columns. Always find a pane by its agent name, never by its number: the numbers change.
- A pane whose CLI ended stays open with its last screen. A missing pane was never opened, or a person closed it. The Architect opens the panes.

## Failures and their causes

| What you see | The usual cause | What to do |
|---|---|---|
| `send` gives 2 and "`<agent>` has no pane" | A wrong name, or the pane is not open | Check `loopness pane list`. Tell the person, or the Architect. |
| The recipient does not answer | It works, or a dialog waits for a person | `loopness capture <agent> 50`. If a dialog waits, tell the person. |
| `send` gives 3, and the recipient works | The CLI put the message in its queue | `loopness capture <agent> 30`. Your text in the transcript and an empty input line: the CLI took it. |
| The screen shows an old output that does not change | The CLI ended, and the pane shows its last screen | Tell the person. |

## The short model

3 commands, each in 1 direction:

- **send:** text to 1 agent;
- **broadcast:** text to each agent;
- **capture:** text from 1 agent.

The other rules are good conduct: sign your messages, do not broadcast a question, do not send a message to yourself, never press Enter in an other pane, and run `capture` before `send` when you are not sure.
