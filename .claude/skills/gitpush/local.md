# gitpush: the rules of this repository

- **The branch names:** `s<n>-<topic>` for a session of `docs/ROADMAP.md`, or `<type>/<topic>` (`AGENTS.md`, rule 4). A branch `s<n>-<topic>` is a feature branch: stay on it.
- **Do not merge the pull request.** Stop after Step 5, and give the person the URL. The maintainer merges (`AGENTS.md`, rule 4). So Steps 6 and 7 of the skill do not apply.
- **The checks before a commit:** all 5 checks of `AGENTS.md`, "The checks", must pass.
- **The leak scan** runs before each push through `.githooks/pre-push`. A finding stops the push. Only the maintainer adds a text to `scripts/scan-allow.txt` (`AGENTS.md`, rule 5).
- **A merge into `main` is not a release.** The maintainer starts the release workflow by hand with the tag `v<version>` (`docs/release.md`, "The next releases").
