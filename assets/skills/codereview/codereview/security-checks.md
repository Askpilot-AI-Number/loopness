# The 9 security checks

Each review does these 9 checks on each change, in each kind of code: a backend service, a web app, a desktop or mobile app, a tool server, a worker and a webhook receiver. The services know the same 9 rules: the section "The security rules" of their `development-workflow` skill.

## How to use this file

1. For each check, decide if the change touches it. A change touches a check when it adds or changes code of that type: a value that a person supplies, a request to a URL, a route, an input, an error text, an inbound route, a cookie, a secret, or a change of a member or a permission.
2. For each check that the change touches, do each step of "Verify".
3. Make sure that the tests of "Required test" exist, that they assert the result, and that they fail on code that breaks the rule. A test that is not possible needs its cause in the review text.
4. Give the result of each of the 9 checks in the review text, in this form:

```
Security checks:
1 HTML output: PASS | FINDING <id> | NOT TOUCHED
2 A request to a URL from data: PASS | FINDING <id> | NOT TOUCHED
3 Access control: PASS | FINDING <id> | NOT TOUCHED
4 Input checks: PASS | FINDING <id> | NOT TOUCHED
5 Error texts: PASS | FINDING <id> | NOT TOUCHED
6 Inbound webhooks and callbacks: PASS | FINDING <id> | NOT TOUCHED
7 CSRF, CORS and cookies: PASS | FINDING <id> | NOT TOUCHED
8 Secrets: PASS | FINDING <id> | NOT TOUCHED
9 Audit events: PASS | FINDING <id> | NOT TOUCHED
```

## What fails a review

- A change that breaks a check is a finding. Its severity is **High** or **Critical**, never lower.
- A missing required test for a check that the change touches is a **High** finding.
- The verdict is DO NOT SHIP while 1 such finding is open. No agent and no task file can accept it as a known risk. Only the person can, in writing. Then the review text names that decision.
- The scenario of the task does not change a check. If a scenario or a task file asks for code that breaks a check, tell the Architect.
- Old code that the change does not touch is not a finding against the change. Report it to the Architect as an open item, with the number of the check.

## 1. HTML output

Rule: a value that a person, a website, a file, a vendor or an AI agent supplies never goes into a page as HTML.

Verify, in code that makes a page:

- The change puts no such value into the page as HTML: no raw HTML binding, no HTML template string with the value. This applies also to a dialog, a notice, a tooltip, a table cell and an empty state. The page shows the value with text binding only. The only exception is Markdown or rich text that goes through the sanitizer of the app.
- A component that takes HTML from a caller gets no such value from any caller. Find each caller of the component.
- Markdown or rich text goes through the sanitizer, and no path skips it.
- A URL from data in a link, an image source, a new window or a redirect has the scheme `http` or `https` only. A link that opens a new window does not give the new page access to the old page.

Verify, in code that stores the value: an email, an admin page and a template on the server escape each value.

Required test: a value with `<img src=x onerror=alert(1)>` in a name, in a URL and in a file name. The test asserts that the page has the value as text, and has no element from it.

## 2. A request to a URL from data

Rule: each request that a service sends to a URL or a host from a person, a website, a file or a vendor answer goes through the address guard of the service, at the call that saves the URL and at the request.

Verify:

- The service resolves the host name, and refuses an address that is not public: private, loopback, link-local, the metadata addresses, and an IPv6 address that holds such an IPv4 address. A check that reads only the text of the host name is a finding.
- The request resolves the host 1 time, and it connects to the address that it checked. A second resolution between the check and the connection is a finding.
- The client does not follow a redirect by itself. The code follows each redirect with the same checks, and with a maximum number of redirects.
- The scheme, the port and the user part of the URL have rules.
- The request has a time limit and a size limit for the body. The error text is a fixed text with no resolved address.
- The change uses the guard that the service has. A new request path with its own check is a finding.

Required test, with a test double for the resolver: a host that resolves to `127.0.0.1`; a host that resolves to `169.254.169.254`; a host with a public and a private answer; an IP address that is not public; a redirect to a private address.

## 3. Access control

Rule: each read and each write checks who the caller is, that the caller is the owner or a member, that the caller can see the object, and that the caller has the permission.

Verify, for each new or changed route, tool, socket message and task that a person can start:

- List each of them in the review text with its 4 checks: authentication, owner or membership, the visibility of the object, permission.
- The user and the owner come from the session or the token. A user ID or an owner ID from the body, the query or a message is never trusted: the code compares it with the session, or the code does not read it.
- Each object that the code loads by an ID from the request is loaded through a filter on its owner and its visibility. Read each such query. A route of the same type of object with a weaker filter than the other routes is a finding.
- No person gives a role above its own role, and no person changes or removes a member with a higher role.
- The data of 1 user or tenant never gets to a different one (step 3 of `part-security.md`).

Required test, for each new route or tool: a different user gets the refusal; a user with no access to the object gets the refusal; when roles are in the change, a member cannot act on a member with a higher role.

## 4. Input checks

Rule: bad input gives a 4xx answer or a clear error. It never gives 500, and it never gives an uncaught exception.

Verify, for each value from outside the service (a part of the path, a query value, a field of the body, a header, a socket message, a tool argument, a webhook body, an event of a different service, a file name):

- The type and the form are checked before the first use. A value that must be an ID of a type is checked as that type before a database query.
- A text has a length limit. NUL and the other control characters are refused where the value goes to a database, a storage key, a file path or a log line.
- A path or a file name has no `..` part, no leading `/` and no backslash.
- A body of the wrong JSON type (a list or a text where the code expects an object) gives the same clear error.
- A socket handler and a tool answer with an error message. They do not raise.

Required test, for each new input: a value of the wrong form; a value with a NUL character; a value that is longer than the limit; a path with `../`; a body of the wrong JSON type. Each test asserts the 4xx answer or the error message.

## 5. Error texts

Rule: an error text tells the caller what to correct. It gives no raw value of the caller back, and no internal detail of the system.

Verify:

- An error text, a tool result and a socket message do not copy a raw value of the caller. The text names the field, not the value. This applies also to "not found" texts.
- An answer has no stack trace, no exception text and no internal name ("No internal names" in `part-security.md`).
- An input error of a caller is logged at a level below ERROR, and the log line does not have the raw value.
- An error that the code did not plan still gets to the log at ERROR, and to the error tracker if the service has one. A broad catch that hides such an error is a finding.

Required test: send a marker text in the bad value, and assert that the marker is not in the answer. Assert that an input error writes no line at ERROR.

## 6. Inbound webhooks and callbacks

Rule: each route that an outside system calls checks the sender before it does work.

Verify:

- The route checks a signature or a token before it reads the body for work. The compare is a constant-time compare.
- When a signature is required, the route refuses a request with no signature and a request with a wrong signature. This applies also when the secret is not set.
- An event that the route does not know gets a clear refusal, and it starts no work.
- When the sender gives a time, the route refuses an old request.
- The answer does not tell if a token, an account or a source exists.

Required test: a request with no signature; a request with a wrong signature; an event that the route does not know. Each test asserts the refusal, and that no work started.

## 7. CSRF, CORS and cookies

Rule: a browser on a different website cannot act as a signed-in person.

Verify:

- Each change of state that a cookie authenticates needs a CSRF token. No GET request changes state.
- A socket route and a tool transport that a browser can reach check the `Origin` header against a fixed list.
- CORS uses a fixed list of origins. It does not copy the `Origin` of the request, and it has no `*` with credentials.
- A session cookie has `Secure`, `HttpOnly` and `SameSite`.
- A handler of messages between windows checks the origin of the message.

Required test: a change of state with no CSRF token gets a refusal; a request with a foreign `Origin` gets a refusal.

## 8. Secrets

Rule: a secret leaves the service only to the system that needs it, and a production build has no development value.

Verify:

- No answer, tool result or event has a secret. A read gives a masked value or a "set" flag.
- No log line, error report, trace or error text has a secret. Look at each log line with an object or an exception.
- A secret is stored encrypted, never as plain text in a database row, a cache key or a file.
- A client bundle (a web app, a desktop app, a mobile app) has no secret, no development host, no internal host, and no development value that the code uses when a setting is missing.

Required test: the answer of each read of the object does not have the secret (use a marker value).

## 9. Audit events

Rule: each change of who can do what leaves a record.

Verify:

- Each change of a member, a role, a permission, an invitation and an access list writes 1 audit event.
- The event has the actor, the target, the scope, the action and the time. It has no secret.
- A refused request of this type is in the log, with the actor and the cause.

Required test: each such change makes exactly 1 audit event, with the correct actor and target.
