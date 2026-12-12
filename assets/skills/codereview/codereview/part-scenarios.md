# Part: scenarios

You check each scenario of the reviewed service against its test and against the code. Write each finding in the form of `finding-format.md`.

A task bundle can have a `scenarios.md` file with Given / When / Then scenarios. The person approved it before the dispatch. Each scenario has an ID (`SC1`, `SC2`, ...) and 1 owner service. If the bundle has no `scenarios.md`, skip this part.

## Steps

- Read `scenarios.md`. Find the scenarios that the reviewed service owns.
- For each scenario, find the test with the ID at the start of its name, in lower case: `test_sc3_...`, `sc3_...`. Search the diff, not the full repository.
- **The result of each test comes from the gate.** The gate runs the full suite. In parts mode, the gate runs at the same time as you: do the reading first, and run `loopness review wait-gate <review folder>` before you use a test result. Exit 5: the gate still runs, so run it again. Exit 3: the gate is red, so stop. A green `tests` check means that each test passed or was skipped. Read each scenario test: a skip marker or a skip condition on a scenario test is a finding.
- Read each test. It must assert each `Then` line of its scenario. It must make the `Given` lines with the concrete values of the scenario.
- **Read the code path of each scenario too.** The code must do what the `Then` lines say for the `Given` values. A test can pass with a test double that hides the real behavior.
- A scenario with no test, a test that fails, or a test that does not assert the `Then` lines is a **High** finding.
- Make sure that the `Scenarios:` line of the DONE report agrees with what you found.
- If a scenario is wrong, or the code cannot meet it, this is not a finding against the service. Tell the Architect. Only the person changes `scenarios.md`.

## A bug scenario must fail on the old code

A scenario with a `Reproduces:` line reproduces a bug. Run its test on the old code: `HEAD` with the test files of the change. Do it in a temporary copy, never in the working tree of the service. Do the copy, the test file and the test run in 1 call:

```bash
loopness exec --agent <service> sh -c 'd=$(mktemp -d) && git archive HEAD | tar -x -C "$d" && cp <test file> "$d/<test file>" && cd "$d" && <the command of 1 test>; echo "TESTS-EXIT $?"; rm -rf "$d"'
```

The section "The tests of the change" of the language pack gives the command of 1 test. Copy each test file of the change that the test needs.

- The test must fail, and the failure must show the bug: a `Then` assertion, or the error of the bug.
- The test passes on the old code: it does not reproduce the bug. This is a **High** finding.
- The test does not run on the old code (an import error, or a name or a fixture that only the change adds): it does not prove the bug. This is a **Medium** finding. Give the error line.
- The copy cannot run (for example, the tests need a step that the copy does not have): this is not a finding. Write the cause in the review text.
- A bundle with no `Reproduces:` line: skip this step.

## Not your area

The mutants and the strength of the other tests belong to the tests part. Logic outside the scenarios belongs to the correctness part. A problem that you see there is 1 line for the lead, not a finding.
