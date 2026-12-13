---
name: language-pack
description: The rules and the commands of Java for this service, with Maven or Gradle - the usual check commands, the test name of a scenario, the tests of the change, the installed versions, and the mutation check. Load it with development-workflow for each code change of this service.
---

# Language pack: Java

This pack gives the usual form of each command of Java, with Maven or with Gradle. The repository decides: use the commands of its CI and the build tool of the repository first. `loopness info` gives the commands of the service profile, and they win over this pack. Run each command with `loopness exec sh -c '<command>'` (the `development-workflow` skill).

A repository with `pom.xml` uses Maven. A repository with `build.gradle` or `build.gradle.kts` uses Gradle. When the repository has a wrapper script of its build tool, use it as the CI does.

## The checks

| Check | Maven | Gradle | Note |
|---|---|---|---|
| `lint` | the lint plugin of the repository | `gradle check` | The lint tools of Java are plugins (for example Checkstyle). Use the goal or the task that the CI runs. |
| `format` | the format plugin of the repository, in its check form | the same | A format check changes no file. A goal or a task that applies the format rewrites files: it is not a check. |
| `types` | `mvn -q compile` | `gradle compileJava` | The compiler checks the types. |
| `tests` | `mvn -q test` | `gradle test` | |
| `coverage` | `mvn -q verify` with the plugin `jacoco-maven-plugin` | `gradle test jacocoTestReport` with the plugin `jacoco` | Maven writes `target/site/jacoco/jacoco.xml`, with the branches: `coverage_report = "target/site/jacoco/jacoco.xml"`. Gradle with `xml.required = true` writes `build/reports/jacoco/test/jacocoTestReport.xml`. |

- Never add a plugin or a dependency to the build file for a check. If a check needs a plugin, give the change to the person.

## The test name of a scenario

A JUnit 5 test method starts with the ID of the scenario in lower case, then `_`:

```java
@Test
void sc3_zeroCreditsGives402() {
    assertEquals(402, billing.charge(account));
}
```

The test checks each `Then` line with an assertion. Put the test in the test folder of the build tool (`src/test/java`), in the package of the code.

## The tests of the change

- Maven, 1 class: `mvn -q test -Dtest=BillingTest`. The tests of a scenario: `mvn -q test -Dtest='BillingTest#sc3_*'`. Give the `_`: `sc3*` also selects `sc30_…`.
- Gradle: `gradle test --tests 'com.example.BillingTest'`, and `gradle test --tests 'com.example.BillingTest.sc3_*'`.

## The installed version

- The build file gives the version of each dependency. If the repository has a lock file, the release uses it.
- Read the source or the documentation of the version of the build file before you say what a library does.

## The mutation check

- The copy needs no build folder: copy with `tar --exclude=./target --exclude=./build -cf - . | tar -xf - -C "$d"`.
- Change 1 line with `perl -pi -e 's/old/new/' <file>`. First check that the old text is in the file: `grep -q 'old' <file> &&`.
- A mutant that does not compile is not caught: correct it, so that it compiles.

## The traps

- Maven with `-q` prints no line for a run that passes: read the exit code.
- A test class is not found when its name does not match the pattern of the build tool. Use the names of the repository, for example `*Test`.
