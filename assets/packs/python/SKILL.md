---
name: language-pack
description: The rules and the commands of Python for this service - the usual check commands, the test name of a scenario, the tests of the change, the installed versions, and the mutation check. Load it with development-workflow for each code change of this service.
---

# Language pack: Python

This pack gives the usual form of each command of Python. The repository decides: use the commands of its CI, its scripts and its Makefile first. `loopness info` gives the commands of the service profile, and they win over this pack. Run each command with `loopness exec sh -c '<command>'` (the `development-workflow` skill).

## The checks

| Check | The usual command | Note |
|---|---|---|
| `lint` | `ruff check .` | Never add `--fix`: it changes files. |
| `format` | `ruff format --diff .` | It changes no file. It prints each line that the formatter changes, and gives exit 1. `--check` names only the first change of each file. `ruff format .` with no `--diff` or `--check` rewrites files: it is not a check. |
| `types` | `mypy .` | Some repositories check only a folder, for example `mypy src`. |
| `tests` | `pytest` | |
| `coverage` | `pytest --cov=. --cov-branch --cov-report=xml` | The package `pytest-cov`. It writes `coverage.xml` in the Cobertura format, with the branches: `coverage_report = "coverage.xml"`. |

- A repository with `uv.lock` runs each tool through uv: `uv run pytest`, `uv run ruff check .`. A repository with a different tool for its environment uses the run command of that tool.
- A repository with `tox.ini`, `noxfile.py` or a Makefile can give the same checks: use them.
- Never install a package. If a check needs a package, give the command to the person.

## The test name of a scenario

pytest runs only the functions whose name starts with `test_`. Put the ID of the scenario in lower case after `test_`:

```python
def test_sc3_zero_credits_gives_402():
    assert charge(account) == 402
```

The test checks each `Then` line with `assert`. Use the test folder of the repository (usually `tests/`), and its fixtures (`conftest.py`).

## The tests of the change

- 1 file: `pytest tests/test_billing.py`.
- The tests of a scenario: `pytest -k "sc3_"`. `-k` selects each test whose name has the text. Give the `_`: `-k sc3` also selects `test_sc30_…`.
- 1 test: `pytest "tests/test_billing.py::test_sc3_zero_credits_gives_402"`.

## The installed version

The installed package and the lock file can have different versions. The release uses the lock file.

- `uv.lock`: `awk '/^\[\[package\]\]/{p=0} /^name = "<pkg>"$/{p=1} p' uv.lock` prints the block of the package with its version. Do not use `grep -A2`: it also finds the lines of the dependencies.
- `requirements.txt` with `~=` or `>=` has no lock: the build gets the newest match. Say so in your report.
- The installed version: `python3 -m pip show <pkg>`, or `uv pip show <pkg>`.

## The mutation check

- Change 1 line in the copy with `perl -pi -e 's/old/new/' <file>`. First check that the old text is in the file: `grep -q 'old' <file> &&`.
- The copy needs the virtual environment of the repository (`.venv`): copy it too. Do not make a new virtual environment in the copy.
- **An editable install** (the default of `uv sync`) imports the code of the working tree, not the code of the copy: then each mutant survives. So run the tests of the copy with the source of the copy first: `PYTHONPATH="$d/src:$d" .venv/bin/python -m pytest <the test files>`.

## The traps

- `python` can be Python 2 or missing on a computer: use the command of the repository, or `python3`.
- A test that imports a name that only the fix adds fails with an import error on the old code. Test at the border of the service.
- A check of the coverage needs the package `pytest-cov`. With no such package, `--cov` gives the error "unrecognized arguments".
- `ruff format --check .` also checks the Python code blocks of Markdown files, for example the skills of loopness in `.claude/`. A repository can leave them out with `extend-exclude = [".claude"]` in the `[tool.ruff]` table of `pyproject.toml`.
