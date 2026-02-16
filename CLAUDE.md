# CLAUDE.md

This file provides guidance to Claude Code (or any LLM agent) when working on this project.

## What this project is

`cargo-llm` is a cargo subcommand (`cargo llm`) that wraps cargo commands with LLM-optimized output filtering. Silent on success, only diagnostics on failure.

## Build and test commands

Use `cargo llm` (this project itself) for development once built:

```bash
cargo llm check          # Type-check (silent on success)
cargo llm build          # Build (silent on success)
cargo llm test           # Run all tests (silent on success)
cargo llm clippy         # Lint (silent on clean)
cargo llm fmt -- --check # Check formatting (silent if clean)
```

For bootstrapping or if cargo-llm isn't installed, use standard cargo:

```bash
cargo test               # 15 unit + 7 integration tests
cargo clippy             # Lint check
cargo fmt -- --check     # Format check
```

## Architecture

Two command paths:

- **JSON path** (`src/commands/json_command.rs`): Handles `check`, `build`, `clippy`. Runs cargo with `--message-format=json`, parses stdout line-by-line, extracts only `compiler-message` diagnostics via their `rendered` field.

- **Text path** (`src/commands/text_command.rs`): Handles `test` and `fmt`. Captures raw output and filters it.
  - `test`: Extracts failure blocks between `failures:` markers (panic messages, assertion details, failed test names). Discards passing test output.
  - `fmt`: Passes through output verbatim on failure. Silent on success.

**Shared code:**
- `src/commands/mod.rs` — `which_cargo()` helper (checks `$CARGO` env var, falls back to `which`)
- `src/filter.rs` — `strip_ansi()` for removing ANSI escape codes
- `src/main.rs` — CLI arg parsing (manual, no clap) and command dispatch

## Key design decisions

- **No clap dependency.** Manual arg parsing preserves `--` separators verbatim, which is critical for `cargo llm test -- --test-threads=1`.
- **Diagnostics to stderr.** All cargo-llm output goes to stderr, keeping stdout clean. Exit codes mirror cargo exactly.
- **Warnings shown same as errors.** Any diagnostic from cargo (warning or error) is surfaced. No suppression.
- **ANSI stripping.** Uses `--color=never` plus a safety-net strip via `strip-ansi-escapes` crate.
- **Exit code clamped to 0-255.** Uses `.min(255) as u8` to avoid truncation bugs.

## Testing

- **Unit tests** in each source file test parsing/filtering logic in isolation (JSON diagnostic parsing, test failure extraction, ANSI stripping, CLI arg parsing).
- **Integration tests** (`tests/integration.rs`) run the compiled binary against fixture projects in `tests/fixtures/`. Each fixture is a minimal Rust project that triggers a specific scenario (clean build, compile error, warning, test failure, bad formatting).

## Conventions

- Rust 2024 edition
- No async — synchronous process spawning throughout
- Minimal dependencies (serde, serde_json, strip-ansi-escapes)
- All output on stderr, never stdout
- Exit code 0 = silent success, non-zero = diagnostics shown
