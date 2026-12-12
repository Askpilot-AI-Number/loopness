# The principles: the lens of a finding

Each finding comes from 1 principle of this list or more. The principles tell a real problem from a preference. They apply to each language.

1. **Clear code is better than ugly code.** Report code that is really ugly: logic in a tangle, patterns that are not the same. Do not report a cosmetic preference.
2. **Explicit is better than implicit.** Report a hidden side effect, a magic value, a flow of control that is not clear.
3. **Simple is better than complex.** Report an abstraction or a pattern that is not necessary. But do not propose a "simpler" form that loses a behavior.
4. **Complex is better than complicated.** When a problem is really complex, ask if the complexity is in order or in a tangle.
5. **Flat is better than nested.** Report deep nesting (3 levels or more of conditions, loops or error handlers). Propose an early return, a guard clause or a new function.
6. **Sparse is better than dense.** Report a line that does too many things, for example a chain of calls that is hard to debug.
7. **The code must be easy to read.** This is the most important principle: people read code 10 times more than they write it. Report each part that is hard to understand.
8. **A special case does not break the rules.** Report a pattern that is not the same as the other code of the service.
9. **But a practical solution is better than a pure one.** A simple solution that works and is clear can be better than a "clean" one that is complex. Use this principle to limit your own proposals.
10. **An error never passes silently.** Report a catch of each error, an error that the code ignores, and a call to an external system with no error handling.
11. **Except when it is silenced on purpose.** An error that the code ignores on purpose, with a comment that gives the cause, is fine.
12. **When it is not clear, do not guess.** If you are not sure that a line is a bug, read more code before you report it.
13. **There is 1 clear way to do a thing.** Report a thing that the code does in different ways in different places.
14. **Now is better than never.** Report an old TODO comment that nobody acts on.
15. **But never is often better than now.** Do not propose a fix in a hurry. If a correct fix needs more context or work of more services, say so.
16. **If the code is hard to explain, it is a bad idea.** If you cannot say in 1 sentence what a block does, it probably needs a refactor.
17. **If the code is easy to explain, it can be a good idea.** Simple code that does what it says is the target.
18. **Separate the parts.** Report a module that does everything, a class that is too large, a part that must be split.
