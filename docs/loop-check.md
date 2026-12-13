# The loop check of S11b (2026-12-13)

This file records 1 full loop of loopness with the real AI agent CLIs. The loop went from the request to the commit of the person. The maintainer drove it in a terminal. The session of S11b only read the panes, the board and the loop log, and it typed nothing into a pane.

## The setup

- **The project:** `sh scripts/sample.sh target/s11b-loop` made the sample project (`examples/sample/`).
- **The session:** it ran on a private tmux server (`LOOPNESS_TMUX_SOCKET=s11b-loop`, tmux 3.7c), with `XDG_CONFIG_HOME` in a scratch folder.
- **The program:** a copy of the debug build of `main` after S11a.
- **Before the loop:** `docker compose run --rm web npm install` and `docker compose up -d` (the container `sample-api`). Then `loopness gate` of each service was green on the clean project.
- **The start:** the maintainer started the session with `loopness` in a terminal.
- **The request:** "Add a shipping fee: an order under 50.00 EUR pays 4.90 EUR of shipping. billing, api and web each need their part."
- **The review mode:** solo, the default.

| Agent | CLI | Version | Model in the title line |
|---|---|---|---|
| The Architect | Claude Code | 2.1.346 | `Opus 5.5 / high` |
| `billing` (Rust, `host`) | Grok Build | 1.0.112 | `Grok 4.7 (high)` (the catalog gave `grok-4.6`: D4) |
| `web` (TypeScript, `compose-run`) | Mistral Vibe | 3.1.5 | `Mistral Large 4.0 / high` |
| `api` (Python, `docker-exec`) | Antigravity CLI | 1.5.30 | `Gemini 4 Hydrogen (High) / high` |
| `codereview-<service>` | Codex | 0.172.0 | `Gpt Luna 6 / medium` |

## The steps

| Time | Step | Result |
|---|---|---|
| 19:40 | The start | The Architect and the board. The first run typed `/loopness-init`. |
| 19:41 | `/loopness-init` | 1 minute. It ran the 9 check commands of the 3 services, and each passed. It wrote 1 `local.md` for each service. `doctor` found no problem. |
| 19:44 | The setup commit | The maintainer committed the 3 `local.md` files. |
| 19:45 | The plan | The `product` skill: 12 scenarios, a contract (490 and 5000 cents), and 1 task file for each service, in the plan dialog of Claude Code. |
| 19:48 | The approval and the dispatch | `pane open` of the 3 services. `/teamwork` to each, with exit 0. The board added B1, B2 and B3 with `build`. |
| 19:51 to 19:54 | `DONE` | `web` after 3 minutes, `api` after 4, `billing` after 5.5. Each reported its checks, all scenarios, and all mutants caught. |
| 19:51 to 19:54 | The reviewers | `reviewer open` for each service. Each Codex reviewer showed the update question (0.172.0 → 0.177.4). `send` typed nothing into it, and the board showed `you`. |
| 19:54 to 20:57 | The reviews | 3 reviews with SHIP and 0 findings. The gate ran in each review. The reports of the reviewers did not reach the Architect: D1. |
| 20:57 | SHIP | The Architect closed the 3 reviewers, sent `/clear` to the 3 services, and told the maintainer to commit. |
| 21:00:36 | The commit | The maintainer committed the 6 files on `develop`. |
| 21:00:56 | `done` | The board saw the 3 commits, set B1, B2 and B3 to `done`, and sent `COMMITTED`. 1 of the 3 messages was lost: D3. |
| 21:03 | The stop | The red button of the Architect stopped the session. |

`loopness review numbers`:

```
DATE        REVIEWER            SERVICES  MODE  MIN  FIX  FINDINGS  VERDICT
2026-12-13  codereview-web      web       -     10   0    0/0/0     SHIP
2026-12-13  codereview-api      api       -     51   0    0/0/0     SHIP
2026-12-13  codereview-billing  billing   -     30   0    0/0/0     SHIP
```

The minutes include the time that each review waited for the maintainer (D1).

## The defects

| # | Defect | Evidence | Fix |
|---|---|---|---|
| D1 | **The sandbox of Codex.** Codex runs each command in its sandbox. The sandbox blocks the socket of the tmux server and of Docker, and the writes outside the agent folder. So `loopness send` said "the session sample does not run", and `loopness gate` said "the container `sample-api` of `api` does not run". Each command of the loop and each note in `.communication.md` asked the maintainer. Codex did not see that its sandbox blocked the command, so it did not ask to run it outside the sandbox. 1 reviewer tried `loopness start` and `loopness --no-attach`. | The 3 reviewer panes. `codex sandbox -- tmux -L s11b-loop list-sessions` gave "error connecting to … (Operation not permitted)". | SC276, SC277, SC278, SC279 |
| D3 | **A lost `COMMITTED` message.** The board started 1 `send` for each commit, all at the same time. The third send found the text of an other send in the input line: "(NOT sent: the input line has text)". | The loop log at 21:00:58. | SC280 |
| D4 | **The model of Grok Build.** Grok Build 1.0.112 lists only `grok-4.7`. The catalog gave `grok-4.6`. Grok started with Grok 4.7, and after `/clear` it showed "Couldn't switch model: Invalid params: "unknown model id"". | The `billing` pane, and `grok models`. | The catalog |
| — | **The update question of Codex.** Each new reviewer pane showed it, until the maintainer selected "Skip until next version". The maintainer decided: loopness turns the update check of Codex off. | The 3 reviewer panes. | SC277 |

**D2 is not a defect.** While a Codex reviewer waited for an approval, its review box showed "working". A probe with Codex 0.172.0 showed `PermissionRequest` before the approval, and `@loopness-waiting` stayed set for 6 minutes. In the loop, the options of the pane were probably read after the approval of the maintainer.

## The check of the fix

The new build, in a copy of the sample on a private tmux server, with Codex as the Architect:
- The pane showed no update text.
- The start command had `-c check_for_update_on_startup=false` and `--add-dir <the task folder>`.
- Codex ran `loopness pane list` and `loopness log` with no question. `pane list` reached the tmux server, so the command ran outside the sandbox. No `PermissionRequest` came.

## What the maintainer did by hand

- **The questions:** the update question of 3 Codex panes.
- **The approvals in the Codex reviewers:** the Docker commands, the writes to `.communication.md`, `loopness gate` and `loopness send`.
- **The text after D1:** 3 times, a request to send the report again outside the sandbox.
- **The commits:** 2 commits, with a command line from the session of S11b.

## Not checked in this loop

- **No FIXED round:** the 3 reviews had no finding, so the routing of `FIXED` to a reviewer did not run.
- **No work (`--work`), and no parts mode.**
- **The other CLIs as reviewers:** only Codex reviewed.
- **The first start of Codex in a new folder:** the trust of the hooks of loopness stayed from S11a.
