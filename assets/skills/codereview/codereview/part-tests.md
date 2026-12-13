# Part: tests

You check that the tests find a fault in the changed code: the mutants, the strength of the tests and the CRAP rules. Write each finding in the form of `finding-format.md`.

This part needs tests that pass: a mutant needs a suite that passes. If the tests of the gate do not pass, do this part in the next round. In parts mode, the gate runs at the same time as you: read the change and select your mutants first, then run `loopness review wait-gate <review folder>` before your first mutant. Exit 5: the gate still runs, so run it again. Exit 3: the gate is red, so stop.

## The test rules of the service

The language pack of the service gives its test names and its test commands. The `local.md` file next to it, and the `AGENTS.md` of the service, can give more test rules. Judge the tests by the rules that the service followed.

## Mutants

Each service makes 1 to 4 mutants for each changed function with logic. It gives the list in `.communication.md`, and the line `Mutants:` in its DONE and FIXED reports.

- Make sure that the mutant list covers the changed functions with logic.
- Make 1 or 2 mutants of your own in the changed function with the most risk: money, access, the data of 1 user or tenant, a change of state, or the function with the highest CRAP in the table of the gate. Examples: invert a condition, change a boundary (`<` to `<=`), remove a call, return a different value.
- Put each mutant in a temporary copy of the service, never in the working tree. Make the copy, put in the mutant and run the tests in 1 call:

  ```bash
  loopness exec --agent <service> sh -c 'd=$(mktemp -d) && cp -a . "$d" && cd "$d" && <the change> && echo MUTANT-APPLIED && { <the tests command> <the test files>; echo "TESTS-EXIT $?"; }; rm -rf "$d"'
  ```

  The section "The mutation check" of the language pack gives the form of the change for the language, and the folders that the copy does not need.
- Run the tests that cover the lines of the mutant. If you do not know them, run the tests of the changed module.
- Read the output. A mutant counts only with the line `MUTANT-APPLIED`. With no such line, the copy or the change failed: correct the command, and run the mutant again. The mutant is caught when `TESTS-EXIT` is not 0.
- A mutant that survives all tests is a finding: a test runs the code, but it does not assert the behavior.

## CRAP

The `crap` check of the gate (`gate.md`) has the table of the changed functions: CRAP, CC, ΔCC (the change of the CC against the base), the coverage, the place and the name. A row with `!` is above the limit of the project (`loopness info`, `CRAP limit`).

- **The no-growth rule:** a changed function with CC above the limit must not be `new`, and its ΔCC must be 0 or less. Tests cannot bring such a function below the limit. A violation with no written cause in `.communication.md` is a finding. A written cause is yours to accept or reject.
- A row with `!` and CC at or below the limit needs more tests of its branches. It is a finding when the uncovered branches have logic.
- Each `n/a` row needs a written cause in `.communication.md`: the report does not list its file, or no test runs it.
- When `crap` is `skip` because the profile has no `coverage_report`, write 1 line for the lead.

## The strength of the tests

Check category 9 Testing of `review-categories.md`. Also:

- A test that asserts only a test double (that the double was called) does not test the behavior. It is a finding when it is the only test of a behavior.
- A test of an error path must make the error reach the code under test. An inner guard can absorb the error that the test injects.

## Not your area

The scenario tests belong to the scenarios part. A bug in the code belongs to the correctness part. A problem that you see there is 1 line for the lead, not a finding.
