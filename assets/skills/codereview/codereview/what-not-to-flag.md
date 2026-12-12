# What is not a finding

Each part applies this list before it writes a finding. A precise review also means fewer false findings.

A hard review is not a pedantic review. Do not report:

- **A style preference that does not change how easy the code is to read:** quotes, trailing commas, blank lines. Report it only when it breaks a rule of the service.
- **A missing type on a small internal helper.** Types are important on a public interface, not on each helper.
- **A missing comment on code that is clear.**
- **A theoretical improvement,** for example "this can be a lazy sequence" when the list is always small. Optimize for the real load.
- **A refactor of code that the change does not touch.** A review of a change of 10 lines does not permit a rewrite of the 200 lines around it.
- **An abstraction that is not necessary yet.** 3 similar blocks are fine.
- **A convention of the framework that you do not like.** Code that does a thing the way of its framework is not a finding.
- **An old problem.** A pattern that was there before, and that the change only copies, is an item for the full repository, not a task of this change. Say so, and continue.
- **An old diagnostic of a check:** a diagnostic in a file or on a line that the change does not touch. Only an effect of the change is a finding.
