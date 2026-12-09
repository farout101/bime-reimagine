# Contributing to Burmify

Thank you for helping. You don't need to write code to make a difference.

## Ways to help

- **Report a wrong word.** If Burmify suggests the wrong Burmese for what you
  typed, or misses a spelling people use in chat, use the
  [wrong word form](https://github.com/farout101/burmify/issues/new/choose).
  Include what you typed and what you expected.
- **Test on your computer.** The [testing checklist](docs/TESTING.md) takes
  10–15 minutes. Windows and macOS especially need people to try them on real
  machines. Report what you find with the bug form.
- **Improve the guides.** The [user guide](docs/USER_GUIDE.md) and the
  [typing guide](https://burmify.site/typing.html) (`web/site/typing.html`)
  should be clear to someone who has never used an input method.
- **Send a code change.** See below.

## Rules that every change keeps

- **Unicode only.** Burmify outputs standard Unicode Burmese. Never add Zawgyi
  output, fonts or conversion.
- **The engine decides, frontends display.** Typing behaviour, ranking and
  learning live in `core/` so every platform gets them. Frontends (`platforms/`)
  only pass keys in and show what the engine returns.
- **Everything stays on the user's computer.** No network access, telemetry or
  cloud features in the keyboard.
- **Dictionary data keeps its source.** Word data comes from
  [myWord](https://github.com/ye-kyaw-thu/myWord) (MIT). Say where new data
  comes from and check that its license allows it (see `core/data/README.md`).

## Building and checking

You need Rust (stable). Then:

```sh
cargo test --workspace                                  # all tests
cargo fmt --all --check                                 # formatting
cargo clippy --workspace --all-targets -- -D warnings   # lints
cargo run --release -p burmify-cli -- --live            # try it in the terminal
```

CI runs the same checks on every pull request. It also builds every package and
installs the Linux ones on Ubuntu, Debian and Fedora. Packaging and
cross-building for Windows: [`packaging/README.md`](packaging/README.md).
How the pieces fit together: the "Layout" section of the [README](README.md).

## Pull requests

- Keep one change per pull request, and describe what a user notices.
- Add a test for a fix or a new spelling (`core/src/engine.rs` and
  `core/src/session.rs` have many examples).
- If users will notice the change, add a line under "Unreleased" in
  [`CHANGELOG.md`](CHANGELOG.md).

By contributing you agree that your contribution is licensed under the
[Apache License 2.0](LICENSE), like the rest of the project.

Security problems: please don't open a public issue. See [SECURITY.md](SECURITY.md).
