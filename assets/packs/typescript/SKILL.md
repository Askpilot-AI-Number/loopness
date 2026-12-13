---
name: language-pack
description: The rules and the commands of TypeScript and JavaScript for this service - the usual check commands, the test name of a scenario, the tests of the change, the installed versions, and the mutation check. Load it with development-workflow for each code change of this service.
---

# Language pack: TypeScript and JavaScript

This pack gives the usual form of each command of TypeScript and JavaScript. The repository decides: use the commands of its CI and the scripts of its `package.json` first. `loopness info` gives the commands of the service profile, and they win over this pack. Run each command with `loopness exec sh -c '<command>'` (the `development-workflow` skill).

## The checks

| Check | The usual command | Note |
|---|---|---|
| `lint` | `node_modules/.bin/eslint .` | Never add `--fix`. Look at the `lint` script of `package.json`: a script with `--fix` changes files, and it is not a check. |
| `format` | `node_modules/.bin/prettier --check .` | It changes no file. It gives exit 1 and names each file that is not formatted. |
| `types` | `node_modules/.bin/tsc --noEmit` | It writes no file. A JavaScript repository with no TypeScript has no type check. |
| `tests` | `node_modules/.bin/vitest run` | With Jest: `node_modules/.bin/jest`. |
| `coverage` | `node_modules/.bin/vitest run --coverage --coverage.reporter=lcov` | The package `@vitest/coverage-v8`. It writes `coverage/lcov.info`, with the branches: `coverage_report = "coverage/lcov.info"`. With Jest: `jest --coverage --coverageReporters=lcov`. |

- Run the tools from `node_modules/.bin/`, or through an `npm run` script. Do not use `npx`: it can download and run a package that is not in `node_modules`.
- **Always give `run` to Vitest.** With a terminal, `vitest` with no `run` starts its watch mode, and it does not end.
- Never install a package. If a check needs a package, give the command to the person, for example `npm install --save-dev @vitest/coverage-v8@<the version of vitest>`.

## The test name of a scenario

Start the name of the test with the ID of the scenario in lower case:

```ts
it("sc3 zero credits gives 402", () => {
  expect(charge(account)).toBe(402);
});
```

The test checks each `Then` line with `expect`. Use the test files of the repository (usually `*.test.ts` or `*.spec.ts` next to the code, or a `tests/` folder).

## The tests of the change

- 1 file: `node_modules/.bin/vitest run src/billing.test.ts`.
- The tests of a scenario: `node_modules/.bin/vitest run -t "sc3 "`. `-t` selects each test whose name has the text. Give the space: `-t "sc3"` also selects a test `sc30 …`.
- With Jest: `node_modules/.bin/jest --runTestsByPath src/billing.test.ts`, and `-t "sc3 "`.

## The installed version

The installed package and the lock file can have different versions. The release uses the lock file.

- The lock file is `package-lock.json`, `pnpm-lock.yaml` or `yarn.lock`. Use the package manager of that file.
- `npm ls <pkg>` prints the installed version of a package and the packages that use it.

## The mutation check

The copy needs `node_modules`, but a copy of it is large. Copy the folder with no `node_modules`, and link it:

```bash
loopness exec sh -c 'd=$(mktemp -d) && tar --exclude=./node_modules -cf - . | tar -xf - -C "$d" && ln -s "$PWD/node_modules" "$d/node_modules" && cd "$d" && grep -q "old" src/billing.ts && perl -pi -e "s/old/new/" src/billing.ts && echo MUTANT-APPLIED && { node_modules/.bin/vitest run src/billing.test.ts; echo "TESTS-EXIT $?"; }; rm -rf "$d"'
```

Do not install packages in the copy.

## The traps

- A `.vue` or `.svelte` file has its own checks: use the scripts of the repository for them.
- A test that imports a name that only the fix adds fails on the old code. Test at the border of the service.
- ESLint 10 reads the flat config `eslint.config.js`. Use the ESLint of the repository with its own config file.
- `prettier --check .` also checks Markdown files, for example the files of loopness: `.claude/`, `AGENTS.md` and `CLAUDE.md`. A repository can leave them out with these lines in `.prettierignore`.
