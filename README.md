# cargo-llm

A cargo subcommand that makes cargo output optimized for LLM consumption: **silent on success, only diagnostics on failure**.

When an LLM agent (like Claude Code) runs `cargo check` or `cargo test` during a coding session, it gets buried in noise — "Compiling foo v0.1.0", "Finished dev target(s)", "Running unittests", "test foo::bar ... ok". None of that helps the LLM fix your code. `cargo-llm` strips all of it away:

- **Success = silence.** Zero output, exit code 0. The LLM knows everything is fine without burning tokens parsing noise.
- **Failure = just the diagnostics.** Only the errors, warnings, panic messages, and assertion details that the LLM needs to fix the problem.

## Installation

```bash
cargo install --path .
```

Or from a git URL:

```bash
cargo install --git https://github.com/anthropics/cargo-for-llm
```

## Usage

```bash
cargo llm check                    # Type-check the project
cargo llm build                    # Build the project
cargo llm clippy                   # Run clippy lints
cargo llm test                     # Run tests
cargo llm fmt -- --check           # Check formatting
```

All extra flags are passed through to cargo verbatim:

```bash
cargo llm check --release
cargo llm test -- --test-threads=1
cargo llm build --features my-feature
cargo llm clippy -- -W clippy::pedantic
cargo llm test my_specific_test
```

## What it filters

### `check`, `build`, `clippy`

Uses cargo's `--message-format=json` to parse structured output. Discards compilation progress messages, artifact notifications, and build-finished events. Only emits the `rendered` text of compiler diagnostics (errors and warnings).

**On success (no warnings):**
```
$ cargo llm check
$ echo $?
0
```

**On failure:**
```
$ cargo llm check
error[E0308]: mismatched types
 --> src/lib.rs:2:5
  |
2 |     "this is not an i32"
  |     ^^^^^^^^^^^^^^^^^^^^ expected `i32`, found `&str`
$ echo $?
1
```

### `test`

Captures cargo test output and extracts only the failure blocks — the panic messages, assertion details, and list of failed test names. Discards "Compiling", "Running", "test foo ... ok" lines, and the summary.

**On success:**
```
$ cargo llm test
$ echo $?
0
```

**On failure:**
```
$ cargo llm test
---- tests::test_add_wrong stdout ----
thread 'tests::test_add_wrong' panicked at 'assertion failed: `(left == right)`
  left: `3`,
 right: `5`', src/lib.rs:12:9

failures:
    tests::test_add_wrong

$ echo $?
101
```

### `fmt`

Runs `cargo fmt` and only shows output on failure. When used with `--check`, shows the formatting diff.

**On success:**
```
$ cargo llm fmt -- --check
$ echo $?
0
```

**On failure:**
```
$ cargo llm fmt -- --check
Diff in /path/to/src/lib.rs at line 1:
-pub fn    badly_formatted(   ) ->i32{
+pub fn badly_formatted() -> i32 {
$ echo $?
1
```

## How it works

Two code paths based on command type:

| Commands | Strategy | How it works |
|----------|----------|-------------|
| `check`, `build`, `clippy` | JSON parsing | Runs cargo with `--message-format=json`, extracts `compiler-message` diagnostics |
| `test` | Text filtering | Captures output, extracts failure blocks between `failures:` markers |
| `fmt` | Text passthrough | Captures output, only emits on non-zero exit |

All output has ANSI escape codes stripped (via `--color=never` + safety-net stripping) so LLMs never waste tokens on invisible control characters.

Exit codes always mirror cargo's exit code exactly.

## Project structure

```
src/
  main.rs                 CLI entry point, arg parsing, command dispatch
  filter.rs               ANSI escape code stripping
  commands/
    mod.rs                Shared cargo discovery (which_cargo)
    json_command.rs       check/build/clippy via JSON message parsing
    text_command.rs       test/fmt via text capture and filtering
tests/
  integration.rs          End-to-end tests against fixture projects
  fixtures/               Small Rust projects exercising each scenario
    clean_project/        Compiles clean, tests pass, formatted
    compile_error/        Type mismatch error
    with_warning/         Unused variable warning
    test_failure/         Failing assertion
    bad_fmt/              Deliberately mis-formatted code
```

## Why this exists

LLM coding agents spend a significant portion of their context window processing cargo output that conveys no useful information. A successful `cargo check` on a medium project can produce 50+ lines of "Compiling" messages. A successful `cargo test` with 100 tests produces 100+ lines of "test foo ... ok". The LLM reads all of it, gains nothing, and has less room for actual reasoning.

`cargo-llm` implements a simple principle: **silence means success**. If the LLM sees no output and exit code 0, it knows everything is fine and can move on. If something is wrong, it sees exactly and only the information needed to fix it.

## Dependencies

Minimal — no async runtime, no heavy frameworks:

- `serde` + `serde_json` — JSON parsing for cargo's structured output
- `strip-ansi-escapes` — ANSI escape code removal

## License

MIT
