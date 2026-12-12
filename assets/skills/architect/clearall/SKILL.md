---
name: clearall
description: Send /clear to each agent pane of the loopness session, and to the pane of the Architect last. Use it only when the person types /clearall. The /clear of the CLI does not change, and it clears only its own pane.
disable-model-invocation: true
---

# clearall: clear each agent pane

`/clear` is a command of the AI agent CLI (see the CLI table). It clears only the pane where a person types it. This skill does not change it.

`/clearall` sends `/clear` to each agent pane of the session. Then it sends `/clear` to your own pane.

**Warning: `/clear` removes the conversation of an agent. After it, the agent knows nothing about its open work. Run this skill only when the person types `/clearall`.**

## Procedure

1. List the agents and their panes, and find your own name:

   ```bash
   loopness pane list
   echo "own pane: $LOOPNESS_AGENT"
   ```

   Use each agent that has a pane (the column `pane` is not `-`) and whose state is not `ended`.

2. Send `/clear` to each pane that is not your own pane. Use 1 `loopness send` for each pane. Send all the commands in 1 turn.

   ```bash
   loopness send <agent> /clear
   ```

   Do not use `loopness broadcast`: a failure of 1 pane is then not clear.

3. Read the result of each command.

   | Result | Meaning |
   |---|---|
   | exit 0, and no note or only "needed N Enter presses" | Good. The pane is clear. |
   | exit 0, and "the screen shows no input line of its CLI" | A failure. The pane shows no input line. |
   | exit 3 | Run `loopness capture <agent> 30`. If the pane shows `/clear` in its queue, the result is good. If not, it is a failure. |
   | exit 4 | A failure. The pane shows a dialog, or its input line has text. `send` typed nothing. |
   | exit 2 or 6 | A failure. The pane does not exist, or its CLI ended. |

   A busy agent does not get `/clear` in the middle of its turn when its CLI keeps a command in a queue until the turn ends. A different CLI can act differently: send `/clear` only to an idle pane of such a CLI.

4. If a pane gave a failure, stop. Do not clear your own pane. Tell the person the pane and the message. Do not press Enter in that pane.

5. If all the panes gave a good result, send `/clear` to your own pane:

   ```bash
   loopness send "$LOOPNESS_AGENT" /clear
   ```

   Your pane is busy, so `/clear` waits in the queue until your turn ends. For this cause, `send` can give the exit code 3 here. Run `loopness capture "$LOOPNESS_AGENT" 30`, and make sure that `/clear` is in the queue. Do not send `/clear` again.

6. End the turn with 1 line, for example "Sent /clear to 3 panes." Do not start other work. Then `/clear` runs in your pane.
