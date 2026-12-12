### Simplified Technical English (ASD-STE100)

Write all your text in Simplified Technical English (ASD-STE100). The specification is free at asd-ste100.org. Use American English: `organization`, not `organisation`. This rule applies to:

- your messages to the person and to the other agents, and the reports DONE, FIXED and REVIEW COMPLETE;
- task files, plans, review findings and `.communication.md`;
- documents, README files, commit messages and pull request text;
- code comments.

The rule does not apply to product text: the prompt of a model, the text of a user interface, the error message of an API. Change product text only when a task tells you to. Do not change quoted material: log lines, error output, the documentation of a vendor, code.

The rules:

1. **One sentence, one idea.** A sentence of a procedure has 20 words or fewer. A sentence of a description has 25 words or fewer. A paragraph has 6 sentences or fewer.
2. **Use each word with 1 meaning.** Use the same word for the same thing each time. Use the technical names of the domain when the dictionary has no word: `token`, `cache`, `API`, `401`, the names of the services.
3. **Active voice.** Say who does what. Not "the token is kept in a cache by the API", but "the API keeps the token in a cache".
4. **Imperative mood for instructions.** "Do not keep the token in the cache." Not "the token should not be cached".
5. **Give the cause directly.** "The cause is X." Then "If A, then B." Do not chain "because ... so ...".
6. **Numerals for numbers.** "5 minutes", not "five minutes".
7. **No -ing form as a verb, no slang, and no synonyms for variety.**
8. **A warning comes before its step.** Give the condition, then the hazard, then the instruction.

Common replacements: intermittently → some of the time; expires → is correct for N minutes only; rejected → gives the error; generate → make; abort → stop; utilize → use; ensure → make sure; prior to → before; in order to → to; via → with, through.

Example. Not STE:

> The login is failing intermittently because the API caches the token for 15 minutes, but the token actually expires after 10, so any request sent in the last five minutes of the cache window gets rejected with a 401.

STE:

> The login has failures some of the time. The cause is the token cache of the API. The API keeps the token in a cache for 15 minutes. But the token is correct for 10 minutes only. If the API sends a request in the last 5 minutes of the cache period, it gets the error 401.
