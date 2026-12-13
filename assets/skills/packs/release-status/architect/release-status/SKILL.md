---
name: release-status
description: List the services with changes that wait for a release, and propose the deploy order. In the integration flow, these are the changes of origin/<integration> that origin/<release> does not have; in the trunk flow, the changes of origin/<release> after the newest version tag. For each service, give 1 sentence about the changes and the number of changed files. Use this skill when the person asks "what to deploy", "what goes to production", "what is not released yet", "release status", "deploy order", or which services to deploy or merge to the release branch.
---

# Release status

A person releases a service when its changes come to the release branch, or when a new version tag comes after them. This skill finds the services with changes that wait for a release, and gives a short report and a deploy order.

This skill only reads. Do not merge, push or deploy. The person merges, pushes and deploys.

## The values of the project

Run `loopness pack show release-status`. It gives `services`: the services of the report. With no value, the report has each service. If the person wants a different list, write it: `loopness pack set release-status services api,web`.

## Step 1: collect the data

Run the command. It fetches `origin` of each service and prints the changes that wait:

```bash
loopness release status
```

For each service, it prints `STATUS`:

- `pending`: changes wait. Then it prints:
  - the range;
  - the number of commits with no merges;
  - the changed files: the runtime files, and the other files (documents, tests, the tooling of the repository and of the AI agents);
  - the diff stat;
  - the subjects of the commits and the merged pull requests;
  - the runtime files by their first 2 folders;
  - the signals of the deploy order: `BUILD/DEPS` (a build file, a lock file, a Dockerfile, a compose file) and `MIGRATION` (a file in a `migrations` folder).
- `up to date`: nothing waits.
- `fetch failed: <the last line of git>`, `no origin/<branch>`, `no version tag`, `no folder` or `not a git repository`: tell the person. Do not guess the state of that service.

## Step 2: write 1 sentence for each service

Read the subjects of the commits, the titles of the pull requests, and the runtime folders. Write 1 sentence that says what changes for the user or for the system. Do not list the files.

If the subjects say too little (for example "fixes" or "wip"), look at the diff of the top folders. Use the 2 ends of `RANGE` with 3 dots, as the command does: `git -C <folder> diff --stat <from>...<to> -- <a top folder>`. 3 dots give the changes since the merge base, so a fix on the release branch does not show as a change. `loopness where <service>` gives the folder. Read the diff of a few files if necessary. Then write the sentence.

If each changed file is not runtime, say so: "No runtime change: a deploy is optional."

## Step 3: decide the deploy order

The order matters only when 1 service needs a change of a different service first. If no rule below applies, say "any order".

1. **The task bundle first.** The changes usually come from a bundle in `tasks/` of your folder. Find the bundle of the commit subjects or of the dates, and look in it for "deploy". A deploy note of the bundle wins over the general rules below.
2. **The owner of a migration first.** A service with a `MIGRATION` signal changes the database. The services that read the same tables come after it: a reader of a new column fails before the migration.
3. **The called service before the caller.** If service A calls a new endpoint or a new field of service B, deploy B first.
4. **A new value of the configuration.** If the code reads a new configuration value or secret, tell the person: the environment needs the value before the deploy.

Give the cause of each rule of the order in a few words, so the person can check it.

## Step 4: name the deploy steps

Read the deploy workflows of each pending service (for example `.github/workflows/`). Do not guess the deploy jobs from the names of the changed files. A wrong "no deploy" leaves a service on old code, and no error shows it.

The flags and the steps of a deploy are facts of the repository. `local.md` next to this skill can give them, for example the flags of a commit message that start a deploy job. Read it first when it exists.

## The form of the report

Keep it short.

```
**Changes that wait for a release:**

| Service | Files (runtime) | Change |
|---|---|---|
| api | 12 (9) | Adds the invoice export, and a migration of the invoice table. |
| web | 4 (4) | Shows the new export button. |

**Up to date:** jobs.

**Deploy order:**
1. api — it owns the migration, and web calls its new endpoint.
2. web
```

- "Files" is the number of changed files. The number in brackets is the runtime files.
- Put a warning before the table if a service needs attention before the deploy. Examples: a commit that looks like work in progress, a commit that is months old, or a failed fetch.
- If no service waits, say: "Nothing waits for a release."
