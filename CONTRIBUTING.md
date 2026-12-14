# Contributing

Thank you for your interest in loopness. The tool is in early development: read the [roadmap](docs/ROADMAP.md) before you start a large change, and open an issue to discuss it first.

## Build and test

You need rustup, git and tmux. rustup installs the Rust version of `rust-toolchain.toml` (decision D26). The tests that need tmux run on Linux and macOS. Each of them starts its own tmux server, so your tmux sessions do not change.

```sh
cargo build
cargo test --locked
git config core.hooksPath .githooks   # 1 time: the leak scan then runs before each push
```

## Before you open a pull request

1. Write the scenario of the behavior in `docs/scenarios/<area>.md`, in Given / When / Then form.
2. Write 1 test for each scenario. The name of the test starts with the ID of the scenario in lower case.
3. Run the 5 checks. All 5 must pass. The quality check needs cargo-llvm-cov 0.9.4 and tmux 3.7c: [docs/quality.md](docs/quality.md) has the bar of each function and the mutants of a pull request.

   ```sh
   cargo fmt --all --check
   cargo clippy --all-targets --locked -- -D warnings
   cargo test --locked
   sh scripts/scan.sh
   sh scripts/quality.sh
   ```

4. Add a line to `CHANGELOG.md`.
5. Open 1 pull request for 1 topic. Tell what the change does and how you tested it.

## Rules of the code and the text

[AGENTS.md](AGENTS.md) has the rules of this repository. They apply to people and to AI agents. The most important ones:

- A fact about a programming language, an AI agent CLI or a tool is data in `assets/catalog/`, not a branch in the code.
- Verify the behavior of tmux and of an AI agent CLI with the installed version, and write the version in the code or the document.
- Write all text in Simplified Technical English: short sentences, active voice, 1 word for 1 thing.
- No private data: no real name, path, key or address of a person or a company.

## A new AI agent CLI or a new language

- An AI agent CLI is an entry in the CLI catalog, with a live check of its start command, its screen and its hooks.
- A language is an entry in the language table and 1 language pack: the patterns, the test rules and the tool commands of that language.

Both are planned for the sessions S3 and S7. Before these sessions are complete, open an issue with the facts that you have.

## License

Your contribution gets the [MIT license](LICENSE) of the repository.
