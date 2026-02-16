# cargo-llm Design

A cargo subcommand that makes cargo output LLM-friendly: silent on success, only errors/warnings on failure.

## Goals

- **Silent on success**: zero output when everything compiles, passes, and formats correctly
- **Useful on failure**: show exactly the diagnostic information needed to fix the problem
- **Full passthrough**: all extra flags forwarded to cargo verbatim
- **LLM-first, human-usable**: optimized for machine consumption but still readable by humans

## Invocation

Installed as `cargo-llm`, invoked as `cargo llm <command> [args...]`.

Supported commands: `test`, `check`, `build`, `fmt`, `clippy`.

Unsupported commands print an error listing the supported set.

## Architecture

```
cargo-llm/
├── src/
│   ├── main.rs              # CLI entry point, arg parsing, command dispatch
│   ├── commands/
│   │   ├── mod.rs
│   │   ├── json_command.rs   # check, build, clippy (JSON message path)
│   │   └── text_command.rs   # test, fmt (text filtering path)
│   └── filter.rs            # ANSI stripping, noise line detection
├── Cargo.toml
├── tests/
│   ├── integration.rs
│   └── fixtures/             # Small Rust projects for integration tests
```

Two code paths based on command type:

- **JSON path** (`check`, `build`, `clippy`): runs cargo with `--message-format=json --color=never`, parses structured output
- **Text path** (`test`, `fmt`): runs cargo with `--color=never`, captures and filters raw text output

Exit code always mirrors cargo's exit code.

## JSON Path: check, build, clippy

1. Run `cargo <cmd> --message-format=json --color=never <extra args...>`
2. Read stdout line by line
3. Parse each line as JSON
4. If `reason == "compiler-message"`: collect `message.rendered` into a buffer
5. Discard all other message types (`compiler-artifact`, `build-script-executed`, `build-finished`)
6. After cargo exits:
   - If exit code != 0 OR diagnostics were collected: print all `rendered` strings to stderr
   - If exit code == 0 and no diagnostics: print nothing
7. Forward cargo's exit code

Diagnostics are buffered rather than streamed to avoid interleaved noise from compilation artifacts.

Stderr from cargo is captured and only forwarded if cargo exits non-zero and no JSON diagnostics were collected (fallback for unexpected error formats).

## Text Path: test, fmt

### cargo fmt

Run `cargo fmt <extra args...> --color=never`. Capture stdout/stderr.

- Exit 0 with no output: emit nothing
- Exit non-zero: pass through stdout/stderr verbatim (ANSI-stripped). When `--check` is used, this is the formatting diff. Otherwise it's error output.

### cargo test

Run `cargo test --color=never <extra args...>`. Capture stdout/stderr.

- Exit 0: emit nothing
- Exit non-zero with test failures: extract failure blocks from stdout. These are the sections between `failures:` markers and the final `test result:` line. This includes failed test names, panic messages, and assertion details.
- Exit non-zero with compilation errors: no test output exists; forward stderr verbatim (ANSI-stripped). These are the compiler diagnostics.

## ANSI Stripping

Pass `--color=never` to cargo. Additionally strip ANSI escape codes from all output as a safety net (downstream tools may inject color). Use the `strip-ansi-escapes` crate.

## Error Handling

- Cargo not found on PATH: print `error: cargo not found` to stderr, exit 1
- Unsupported subcommand: print `error: unsupported command '<cmd>'. supported: test, check, build, fmt, clippy` to stderr, exit 1
- JSON parse failure on a line: skip silently. If cargo exits non-zero with no collected diagnostics, fall back to forwarding raw stderr.
- No subcommand given: print usage message listing supported commands

## Dependencies

- `clap` — argument parsing (derive macros, minimal usage)
- `serde` + `serde_json` — JSON parsing for the JSON path
- `strip-ansi-escapes` — ANSI escape code removal

No async runtime. Synchronous child process spawning and output reading.

## Testing

- **Unit tests**: feed sample cargo output (JSON and text) through filtering logic, assert correct filtered result. Embedded as string literals or test fixtures.
- **Integration tests**: run `cargo-llm` against small fixture Rust projects in `tests/fixtures/`:
  - A clean project (should produce zero output)
  - A project with compiler errors
  - A project with warnings
  - A project with test failures
  - A project with formatting issues
