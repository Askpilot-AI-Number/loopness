# The review categories

Each part does its own categories: the part files name them. For each finding, write the file, the line, the severity (`severity-levels.md`) and the principle (`principles.md`). The language pack of the service has the traps of its language and its frameworks.

## 1. Correctness: the first priority

Bugs first. Everything else comes after them. Logic errors, a missing value, races (a check, then a use of a value that changed), edge cases, wrong use of an API, wrong types.

- Dates and times with no time zone.
- A change of state: find **each** code that writes the state, not only the main one. A bulk write can skip the hooks and the events of the normal write.

## 2. Security: always High or above

Injection, gaps in authentication or access, secrets in the source, input checks, requests to a URL from data, unsafe deserialization, CSRF and HTML injection, data that a person must not see.

- Judge a finding between 2 services at the trust boundary. "The receiver does not check X" is a hole only when the sender does not check X either.
- A secret that goes into an error report or a log line through the local values of a function.
- Do the 9 security checks of `security-checks.md` on each change.

## 3. Performance

A query in a loop, a query with no limit, a missing index on a column that a filter, an order or a join uses, a blocking call in async code, work that is not necessary, memory that grows with no limit.

Do not report micro-optimizations. Report only what causes a problem in production.

## 4. Error handling

A catch of each error, an error that the code ignores, a call to an external system with no handling, error answers of different forms in 1 service, a wrong status code.

## 5. Data integrity

A missing constraint, a missing transaction around a write in more steps, the safety of a migration, a cache that does not get the change.

- Data that more than 1 service uses: a change of a model in 1 service needs the same change in each service that uses the data.
- A change that adds a new check and the data that makes the check pass: look at the time between the migration and the start of the new code.

## 6. Code quality

Limits, so that a finding has a measure and not a feeling:

- **Duplication:** extract the code when 1 logical change needs edits in **3 places or more**. 2 similar blocks are fine.
- **Complexity:** a function of more than about 50 lines, nesting of 3 levels or more, more than 5 or 6 parameters. Propose a new function only when it makes the code easier to read.
- **Dead code:** verify it before you report it. Dynamic calls, events and the rules of a framework can make code look unused.
- **Names and magic values:** report them when the meaning does not come from the context. `for i in range(n)` is fine.

## 7. Architecture

Only when it causes a real problem: coupling that stops a change, circular imports, logic in the wrong layer that causes bugs or duplication, an abstraction that crosses the boundary of a service.

## 8. API design

A missing input check, answers of different forms in 1 service, a list with no pagination, a change that breaks callers with no new version.

## 9. Testing

No tests for a new or changed behavior, error paths with no test, brittle tests (order, time, external state, fixed IDs), tests that depend on each other.

- A test of an error branch proves nothing when an inner guard catches the injected error. Find the layer that catches it.
- A test double returns the value that the real system returns. Example: a cache miss gives "no value", not `false`, when the real client gives "no value".

## 10. Observability

No log line for a call to an external system, a change of state or an error recovery. No record of a sensitive action.

---

What is not a finding: `what-not-to-flag.md`.
