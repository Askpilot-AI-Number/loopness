---
name: language-pack
description: The rules and the commands of Go for this service - the usual check commands, the test name of a scenario, the tests of the change, the installed versions, and the mutation check. Load it with development-workflow for each code change of this service.
---

# Language pack: Go

This pack gives the usual form of each command of Go. The repository decides: use the commands of its CI and its Makefile first. `loopness info` gives the commands of the service profile, and they win over this pack. Run each command with `loopness exec sh -c '<command>'` (the `development-workflow` skill).

## The checks

| Check | The usual command | Note |
|---|---|---|
| `lint` | `go vet ./...` | A repository with its own linter config uses that linter: look at its CI. |
| `format` | `out=$(gofmt -d .); printf '%s\n' "$out"; test -z "$out"` | It changes no file. It prints each line that the formatter changes, and gives exit 1 for a file that is not formatted. `gofmt -w` rewrites files: it is not a check. |
| `types` | `go build ./...` | The compiler checks the types. |
| `tests` | `go test ./...` | `./...` is each package under the folder. With no `./...`, only the package of the folder runs. |
| `coverage` | `go test -coverprofile=coverage.out ./...` | It writes the coverage format of Go (the first line is `mode: set`): `coverage_report = "coverage.out"`. |

- Never install a module or a tool. If a check needs a tool, give the command to the person.

## The test name of a scenario

A test function of Go starts with `Test`. Put the ID of the scenario after it, then `_`:

```go
func TestSC3_ZeroCreditsGives402(t *testing.T) {
	if got := Charge(account); got != 402 {
		t.Fatalf("Charge() = %d, want 402", got)
	}
}
```

The test checks each `Then` line. Put the test in a `_test.go` file next to the code.

## The tests of the change

- The tests of a scenario: `go test -run 'TestSC3_' ./...`. `-run` takes a regular expression of test names. Give the `_`: `TestSC3` also selects `TestSC30_…`.
- 1 package: `go test ./billing`.

## The installed version

- `go.mod` gives the required version of each module, and `go.sum` its checksum.
- `go list -m all` lists each module with the version of the build.

## The mutation check

- Copy the folder with `cp -a . "$d"`.
- Change 1 line with `perl -pi -e 's/old/new/' <file>`. First check that the old text is in the file: `grep -q 'old' <file> &&`.
- A mutant that does not compile is not caught: correct it, so that it compiles.

## The traps

- `go vet`, `go build` and `go test` stop at a compile error of a package that they read.
- An unused import or an unused variable is a compile error in Go. Remove it in the same change.
