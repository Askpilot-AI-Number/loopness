# Scenarios: the embedded assets, the render and the sync

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/assets.rs`.

- An asset is a file in `assets/`. The binary holds each asset.
- The render puts the values of a project into the text of an asset.
- The sync installs the managed files and blocks into a project. The lock file `.loopness/loopness.lock` holds the hash of each installed file and block.
- A managed block is the text between the 2 marker lines `<!-- loopness:begin ... -->` and `<!-- loopness:end -->` in an instruction file, for example `AGENTS.md`.
- A changed target is a file or a block that a person changed after the last sync.

## Scenarios

### SC11 — The binary holds each asset

Given the files in the folder `assets/` of the repository
When Loopness reads its embedded assets
Then it has 1 asset for each file, with the same path and the same bytes
And the assets are in the order of their paths as text, because the search for an asset needs that order

### SC12 — The render puts in the values

Given the text `Project {{loopness:project}}, example {{name}}` and the value `shop` for `project`
When Loopness renders the text
Then the result is `Project shop, example {{name}}`

### SC13 — An unknown token

Given the text `Service {{loopness:colour}}` from the source `skills/x/SKILL.md`, and no value for `colour`
When Loopness renders the text
Then the render fails
And the error names the source `skills/x/SKILL.md` and the token `{{loopness:colour}}`

### SC14 — The first sync adds the files

Given a project with no installed file and no lock file, and 2 managed files `b/two.md` and `a/one.md`
When the sync runs
Then each file is in the project with the managed text
And the lock file has the hash of each file, in path order, with the paths relative to the project root

### SC15 — An unchanged file gets the new version

Given a file that the sync installed and that nobody changed
And a new managed version of the file
When the sync runs
Then the file has the new text
And the lock file has the hash of the new text

### SC16 — A changed file

Given a file that the sync installed and that a person changed
And a new managed version of the file
When the sync runs, and the decision for the file is "keep"
Then the file keeps the text of the person
And when the sync runs again, and the decision is "replace", the file gets the new text

### SC17 — The first sync adopts an equal file

Given a project with no lock file, and a file that has the same text as the managed file
When the sync runs
Then the plan has the action "adopt" for the file
And the file does not change
And the lock file has the hash of the file

### SC18 — The first sync finds a different file

Given a project with no lock file, and a file that has a different text from the managed file
When the sync runs
Then the plan has the action "changed" for the file
And with the decision "keep", the file keeps its text

### SC19 — A file that the package removed

Given 2 files that the sync installed, and a new package that has neither of them
And a person changed 1 of the 2 files
When the sync runs
Then the unchanged file is deleted, and its empty folders are deleted
And the changed file stays
And the lock file has neither of the 2 files

### SC20 — A new block goes at the end of a file

Given an `AGENTS.md` with the text of a person and no managed block
When the sync installs a block into it
Then the file has the text of the person, then the block between the 2 marker lines
And the lock file has the hash of the block

### SC21 — An update changes only the block

Given an `AGENTS.md` with text of a person before and after a managed block that nobody changed
And a new managed version of the block
When the sync runs
Then only the text between the 2 marker lines changes

### SC38 — A block that is not complete

A person can remove a marker line by mistake. Then Loopness cannot know where the block ends, and a write of the block can remove text of the person.

Given an `AGENTS.md` with the first marker line of a block, text of the person after it, and no second marker line
When the sync makes its plan
Then the plan fails, and the error names the file
And the file does not change

### SC39 — A lock path outside the project

Git keeps the lock file, so a clone can bring any path in it. The sync deletes the files of the lock that the package removed.

Given a lock file with the path `../outside.txt`
When Loopness reads the lock file
Then the read fails, and the error names the path

### SC362 — The files that the sync cannot read

Given an asset with a token that has no end
When Loopness renders it
Then the render fails, and the error names the asset and the start of the token
And a target that is a folder makes the plan fail with `cannot read`
And the plan can read a file, and Loopness cannot read it when it writes the block: the sync fails with `cannot read`
And the file does not change
And a new file in a folder that Loopness cannot make gives `cannot make the folder`
