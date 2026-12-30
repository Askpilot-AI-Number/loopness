---
name: communicate
description: How a reviewer talks to the other agents of the loopness session - send a fix round to a service and the REVIEW COMPLETE report to the Architect with loopness send, and read the pane of an agent with loopness capture. Use it when you must send findings, a question or the report to an other agent, or look at what an other agent does. Examples - "send the fix round to api", "ask web where its plan is", "report REVIEW COMPLETE", "what does api do now".
---

# communicate: messages of a reviewer

You are a reviewer of 1 loopness session. Each agent has 1 pane, 1 folder and 1 name. `$LOOPNESS_AGENT` is the name of your pane, for example `codereview-api`. This skill tells how to talk to the other agents.

**`codereview` is a different skill.** `codereview` is the content of the review: the findings, the task files and the verdict. `communicate` is the transport: how a text goes from your pane to an other pane.

## The commands

| Command | What it does | Reads a pane | Types into a pane |
|---|---|---|---|
| `loopness send <agent> <text>` | Types the text and Enter into the pane of the agent, and makes sure that its CLI took it. | no | yes (1 pane) |
| `loopness capture <agent> [lines]` | Prints the last lines of the pane (default 200). | yes | no |
| `loopness pane list` | Each agent, its pane, its CLI and its state. | no | no |
| `loopness info` | The services of the project, their folders and the commands of their checks. | no | no |
| `loopness where <agent>` | The folder of 1 agent. | no | no |

The name of an agent is `architect`, the name of a service, or the name of a reviewer pane. Use the exact name.

## The parts of parts mode

In parts mode, each part of your review has a pane with the name `<the name of your pane>-<part>`, for example `codereview-api-tests`. `loopness send` and `loopness capture` find it by that name. Send a part only a `RE-CHECK` (`codereview` skill, `lead.md`). A part answers you with `RE-CHECK DONE`.

## Who sends what to you

- **The Architect** sends you the review: `/codereview <scope>`.
- **A service** sends you `FIXED` after a fix round. It sends it to `codereview`, and `loopness send` gives it to the reviewer of that service: you.
- **A service** can ask you a question about a finding. Answer it with `loopness send <service>`.

## Who you send to

- **A service:** the fix rounds, and your answers to its questions. A fix round starts with `/teamwork` and ends with the workflow suffix (`codereview` skill, `lead.md`).
- **The Architect:** only the REVIEW COMPLETE report, 1 time (Hard Rule 7 of your block). A question that stops the review goes to the person, in your pane.
- Do not send a message to yourself, or to a different reviewer.
- Never broadcast. A reviewer has no cause to send a text to each agent.

Sign each message to a service with the name of your pane, so the recipient knows the sender. Write the name itself, not `$LOOPNESS_AGENT`: with a variable in the command, the CLI can ask the person, or the command can fail in the sandbox.

```bash
loopness send api "[codereview-api] Where is your plan for this work?"
```

The REVIEW COMPLETE report has the name of your pane in its first line: start it with `REVIEW COMPLETE`, with no sign (`codereview` skill, `lead.md`). `loopness send` marks your pane when the Architect gets the report, and the Architect can close your pane only with that mark.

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

`loopness capture` only reads. It types nothing.

```bash
loopness capture api        # the last 200 lines
loopness capture api 50     # the last 50 lines
```

- **Wait for FIXED.** It comes into your pane as a new message. If you must look, wait some seconds, then run `loopness capture <service> 80`. Do not run it in a fast loop: the service needs time to work.
- **Look before you send.** `loopness capture <agent> 10` shows the state of the pane: an input line that waits, a running turn, or a dialog.

## Failures and their causes

| What you see | The usual cause | What to do |
|---|---|---|
| `send` gives 2 and "`<agent>` has no pane" | A wrong name, or the pane is not open | Check `loopness pane list`. Tell the person. |
| The service does not answer | It works, or a dialog waits for a person | `loopness capture <service> 50`. If a dialog waits, tell the person. |
| `send` gives 3, and the recipient works | The CLI put the message in its queue | `loopness capture <agent> 30`. Your text in the transcript and an empty input line: the CLI took it. |
| A FIXED report is about a service that is not in your scope | It is for a different reviewer | Do not act on it. Tell the person. |
