# Optional packs

[← README](../../README.md)

A pack is a group of skills for a vendor or a task. Each pack is off until you turn it on.

| Pack | What it does | Its values |
|---|---|---|
| `sentry` | The Architect reads a Sentry issue, finds the root cause and the owner service, and sends the fix through the loop. After SHIP, it marks the issue resolved. Each service with a Sentry project gets a skill for its part of the fix. | `organization`, `region` (optional), `projects.<service>.<environment>` |
| `langsmith` | The Architect finds a failed run of the AI agent of the project in LangSmith, and sends the fix through the loop. The services where the agent runs get a skill for their part. | `project`, `filter` (optional), `services` |
| `linear` | The Architect makes and changes the issues of a Linear team. | `team` |
| `release-status` | The Architect lists the services with changes that wait for a release, and proposes the deploy order. | `services` (optional) |

```sh
loopness pack list                                   # each pack: on or off
loopness pack on sentry                              # then run `loopness update`
loopness pack set sentry organization acme           # a value; with no value, it removes it
loopness pack set sentry projects.api.prod api-prod
loopness pack show sentry                            # the values; the skills read them
```

- You do not need to set the values first. At the first use, the Architect asks you for each missing value and writes it with `loopness pack set`.
- `loopness update` installs the skills of each pack that is on, and removes the skills of a pack that you turn off.
- The packs of Sentry, LangSmith and Linear use the MCP server of the vendor. Add it to the CLI of the Architect (and of the services of the pack). `loopness pack show sentry` gives the URL of the Sentry server.
- With the pack `release-status`, the Architect collects the data of each service: ask it what waits for a release. In the integration flow, the data is the commits of `origin/<integration>` that `origin/<release>` does not have. In the trunk flow, the data is the commits of `origin/<release>` after the newest version tag `vX.Y.Z`.
- The rules of your project, for example the flags of a deploy or the form of a Linear issue, go into a `local.md` next to the skill. `loopness update` does not change it.
