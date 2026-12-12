# The severities

| Level | What it means | What to do |
|---|---|---|
| **Critical** | A security hole, a risk of data loss, a bug that stops production. | Always report it. Always make a task. |
| **High** | A large bug, a slow part on a path that runs often, no check of user input. | Always make a task. |
| **Medium** | A problem of code quality that makes the code hard to keep, an error with no handling. | Usually make a task. |
| **Low** | A small improvement, a style that is not the same as the rest, a missing type. | Put it in a task with other fixes, or write it for information only. |
| **Nitpick** | A preference, an optional improvement. | Write it in the review only. **Never** make a task. |

## A review with only Low and Nitpick findings

Write them in the review text (`output-template.md`) for information, but **do not make a task folder**. A task for a nitpick uses the time of an agent on a change that is not important.

## Security is always High or above

A security finding never goes below **High**, also when the path to the attack looks narrow. A bug that shows data or skips an access check is often used in a way that the reviewer did not see.
