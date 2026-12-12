# Part: security and rules

You check the change for security problems and against the rules of the project. Write each finding in the form of `finding-format.md`. A security finding is always High or above (`severity-levels.md`).

## Steps

1. **Security:** category 2 of `review-categories.md`.
2. **The 9 security checks:** `security-checks.md`. Do each check on each change. Write the 9 result lines (`Security checks:`) at the top of your findings. A change that breaks a check, or that has no test for a check that it touches, is a finding at High or above.
3. **The data of each user or tenant.** The data of 1 user, team or tenant must never get to a different one. Check each new query, cache key, file path, storage key, event, URL and log line for its scope. A possible leak is a **Critical** finding.
4. **Internal names:** see "No internal names in a text that a person can read" below.
5. **The rules of the project.** Read the `AGENTS.md` of the service, and the `local.md` files of its skills. Each rule there that the change touches is a check. A change that breaks a rule is a finding. The rule wins over the code.

## No internal names in a text that a person can read

A person, or the AI agent of a person, must not read an internal name of the system. In each review, look at each text that the change gives to a person or to an AI agent: an API error message, a tool result, an event, a text of a user interface, a saved message, an email and a notice.

A change is a **High** finding when it adds or changes such a text, and the text has:

- the text of an exception, the name of an exception class, a stack trace or a module path;
- the name of a vendor, a library or a framework that the system uses behind the feature;
- an internal host, address, port, URL, bucket, storage key, queue name, cache key, table name or environment name;
- the raw body of a vendor response.

These are not internal names: the name of a source that the person connected, a value that the caller sent, and the public names of the product. But check 5 of `security-checks.md` applies to a value that the caller sent: a text does not copy the raw value.

- Make sure that the full detail goes to the log, and that no record that a person can read later has the exception text.
- Make sure that a test gives the error a marker text, and asserts that the marker is not in the text that the person gets.
- An old text of this type that the change does not touch is not a finding against the change. Report it to the Architect as an open item.
- The scenario of the task does not change this rule. If a scenario asks for an exception text or an internal name in such a text, tell the Architect.

## Not your area

Logic, performance and data integrity belong to the correctness part. A problem that you see there is 1 line for the lead, not a finding.
