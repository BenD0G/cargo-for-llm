# cargo-llm Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Build a cargo subcommand (`cargo llm`) that silences cargo output on success and shows only diagnostics on failure, optimized for LLM consumption.

**Architecture:** Hybrid approach — JSON parsing for `check`/`build`/`clippy` (using `--message-format=json`), text filtering for `test`/`fmt`. Single binary, synchronous, minimal dependencies.

**Tech Stack:** Rust, clap (arg parsing), serde/serde_json (JSON parsing), strip-ansi-escapes (ANSI removal)

---

### Task 1: Project Scaffolding

**Files:**
- Create: `Cargo.toml`
- Create: `src/main.rs`

**Step 1: Initialize the cargo project**

Run: `cargo init --name cargo-llm /home/ubuntu/cargo-for-llm`
Expected: Creates `Cargo.toml` and `src/main.rs` with hello world

**Step 2: Add dependencies to Cargo.toml**

Edit `Cargo.toml` to have:

```toml
[package]
name = "cargo-llm"
version = "0.1.0"
edition = "2024"
description = "Cargo subcommand with LLM-friendly output: silent on success, diagnostics on failure"

[dependencies]
clap = { version = "4", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
strip-ansi-escapes = "0.2"
```

**Step 3: Replace `src/main.rs` with a skeleton**

```rust
use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("cargo-llm: not yet implemented");
    ExitCode::from(1)
}
```

**Step 4: Verify it compiles**

Run: `cargo build`
Expected: Compiles successfully

**Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock src/main.rs
git commit -m "feat: scaffold cargo-llm project with dependencies"
```

---

### Task 2: CLI Argument Parsing

**Files:**
- Modify: `src/main.rs`

**Step 1: Write a test for arg parsing**

Create `src/main.rs` with the CLI struct and a test module. The CLI needs to handle `cargo llm <command> [args...]`. When cargo invokes a subcommand, it passes `llm` as the first arg, so `cargo llm check --release` arrives as `["cargo-llm", "llm", "check", "--release"]`. Clap needs to handle this.

```rust
use clap::Parser;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(name = "cargo-llm", about = "Cargo with LLM-friendly output")]
struct Cli {
    /// When invoked as `cargo llm`, cargo passes "llm" as the first arg.
    /// This consumes it. When invoked directly as `cargo-llm`, this is the command.
    #[arg(hide = true)]
    external: Option<String>,

    /// The cargo command to run (test, check, build, fmt, clippy)
    command: Option<String>,

    /// Extra arguments passed through to cargo
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,
}

const SUPPORTED_COMMANDS: &[&str] = &["test", "check", "build", "fmt", "clippy"];

fn resolve_command(cli: &Cli) -> Option<(String, Vec<String>)> {
    let external = cli.external.as_deref();
    let command = cli.command.as_deref();

    match external {
        // `cargo llm check --release` → external="llm", command="check", args=["--release"]
        Some("llm") => command.map(|cmd| (cmd.to_string(), cli.args.clone())),
        // `cargo-llm check --release` → external="check", command=None or first extra arg
        Some(ext) if SUPPORTED_COMMANDS.contains(&ext) => {
            let mut args = Vec::new();
            if let Some(cmd) = &cli.command {
                args.push(cmd.clone());
            }
            args.extend(cli.args.clone());
            Some((ext.to_string(), args))
        }
        _ => None,
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let Some((command, args)) = resolve_command(&cli) else {
        eprintln!("usage: cargo llm <command> [args...]");
        eprintln!("commands: {}", SUPPORTED_COMMANDS.join(", "));
        return ExitCode::from(1);
    };

    if !SUPPORTED_COMMANDS.contains(&command.as_str()) {
        eprintln!(
            "error: unsupported command '{}'. supported: {}",
            command,
            SUPPORTED_COMMANDS.join(", ")
        );
        return ExitCode::from(1);
    }

    eprintln!("Would run: cargo {} {:?}", command, args);
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn test_parse_cargo_llm_check() {
        let cli = Cli::parse_from(["cargo-llm", "llm", "check"]);
        let (cmd, args) = resolve_command(&cli).unwrap();
        assert_eq!(cmd, "check");
        assert!(args.is_empty());
    }

    #[test]
    fn test_parse_cargo_llm_test_with_args() {
        let cli = Cli::parse_from(["cargo-llm", "llm", "test", "--", "--test-threads=1"]);
        let (cmd, args) = resolve_command(&cli).unwrap();
        assert_eq!(cmd, "test");
        assert_eq!(args, vec!["--", "--test-threads=1"]);
    }

    #[test]
    fn test_parse_direct_invocation() {
        let cli = Cli::parse_from(["cargo-llm", "check", "--release"]);
        let (cmd, args) = resolve_command(&cli).unwrap();
        assert_eq!(cmd, "check");
        assert_eq!(args, vec!["--release"]);
    }

    #[test]
    fn test_parse_no_command() {
        let cli = Cli::parse_from(["cargo-llm", "llm"]);
        assert!(resolve_command(&cli).is_none());
    }
}
```

**Step 2: Run tests to verify they pass**

Run: `cargo test`
Expected: All 4 tests pass

**Step 3: Verify `cargo llm` usage message works**

Run: `cargo run -- llm`
Expected: Prints usage message with supported commands, exits 1

**Step 4: Commit**

```bash
git add src/main.rs
git commit -m "feat: add CLI argument parsing with cargo subcommand support"
```

---

### Task 3: ANSI Stripping Utility

**Files:**
- Create: `src/filter.rs`
- Modify: `src/main.rs` (add `mod filter;`)

**Step 1: Write the failing test**

Create `src/filter.rs`:

```rust
use strip_ansi_escapes::strip;

/// Remove ANSI escape codes from a byte slice, returning a String.
/// Non-UTF8 bytes are replaced with the Unicode replacement character.
pub fn strip_ansi(input: &[u8]) -> String {
    let stripped = strip(input);
    String::from_utf8_lossy(&stripped).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_plain_text() {
        assert_eq!(strip_ansi(b"hello world"), "hello world");
    }

    #[test]
    fn test_strip_color_codes() {
        assert_eq!(
            strip_ansi(b"\x1b[31merror\x1b[0m: something went wrong"),
            "error: something went wrong"
        );
    }

    #[test]
    fn test_strip_empty() {
        assert_eq!(strip_ansi(b""), "");
    }

    #[test]
    fn test_strip_bold_and_underline() {
        assert_eq!(
            strip_ansi(b"\x1b[1m\x1b[4mwarning\x1b[0m: unused variable"),
            "warning: unused variable"
        );
    }
}
```

**Step 2: Add `mod filter;` to `src/main.rs`**

Add `mod filter;` near the top of `src/main.rs`.

**Step 3: Run tests to verify they pass**

Run: `cargo test filter`
Expected: All 4 tests pass

**Step 4: Commit**

```bash
git add src/filter.rs src/main.rs
git commit -m "feat: add ANSI escape code stripping utility"
```

---

### Task 4: JSON Command Path (check, build, clippy)

**Files:**
- Create: `src/commands/mod.rs`
- Create: `src/commands/json_command.rs`
- Modify: `src/main.rs` (add `mod commands;`, wire up dispatch)

**Step 1: Write the JSON parsing and filtering logic with tests**

Create `src/commands/mod.rs`:

```rust
pub mod json_command;
pub mod text_command;
```

Create `src/commands/json_command.rs`:

```rust
use crate::filter::strip_ansi;
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::process::{Command, ExitCode, Stdio};

#[derive(Deserialize)]
struct CargoMessage {
    reason: String,
    message: Option<DiagnosticMessage>,
}

#[derive(Deserialize)]
struct DiagnosticMessage {
    rendered: Option<String>,
}

/// Parse a single JSON line from cargo, returning the rendered diagnostic if it's a compiler message.
fn parse_diagnostic(line: &str) -> Option<String> {
    let msg: CargoMessage = serde_json::from_str(line).ok()?;
    if msg.reason == "compiler-message" {
        msg.message?.rendered
    } else {
        None
    }
}

/// Run a cargo command using the JSON message format, printing only diagnostics.
pub fn run(command: &str, args: &[String]) -> ExitCode {
    let cargo = match which_cargo() {
        Some(c) => c,
        None => {
            eprintln!("error: cargo not found");
            return ExitCode::from(1);
        }
    };

    let mut child = match Command::new(&cargo)
        .arg(command)
        .arg("--message-format=json")
        .arg("--color=never")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            eprintln!("error: failed to run cargo: {}", e);
            return ExitCode::from(1);
        }
    };

    let stdout = child.stdout.take().unwrap();
    let reader = BufReader::new(stdout);

    let mut diagnostics = Vec::new();

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue,
        };
        if let Some(rendered) = parse_diagnostic(&line) {
            diagnostics.push(rendered);
        }
    }

    let status = match child.wait() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to wait for cargo: {}", e);
            return ExitCode::from(1);
        }
    };

    let exit_code = status.code().unwrap_or(1) as u8;

    if !diagnostics.is_empty() {
        for diag in &diagnostics {
            eprint!("{}", strip_ansi(diag.as_bytes()));
        }
    } else if exit_code != 0 {
        // Fallback: no JSON diagnostics but cargo failed — forward stderr
        if let Some(mut stderr) = child.stderr.take() {
            let mut buf = Vec::new();
            std::io::Read::read_to_end(&mut stderr, &mut buf).ok();
            if !buf.is_empty() {
                eprint!("{}", strip_ansi(&buf));
            }
        }
    }

    ExitCode::from(exit_code)
}

fn which_cargo() -> Option<String> {
    std::env::var("CARGO").ok().or_else(|| {
        Command::new("which")
            .arg("cargo")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_compiler_message() {
        let json = r#"{"reason":"compiler-message","package_id":"foo 0.1.0","manifest_path":"/tmp/foo/Cargo.toml","target":{"kind":["lib"]},"message":{"rendered":"warning: unused variable `x`\n --> src/lib.rs:2:9\n","level":"warning","code":null,"spans":[],"children":[]}}"#;
        let result = parse_diagnostic(json);
        assert!(result.is_some());
        assert!(result.unwrap().contains("unused variable"));
    }

    #[test]
    fn test_parse_compiler_artifact_ignored() {
        let json = r#"{"reason":"compiler-artifact","package_id":"foo 0.1.0","manifest_path":"/tmp/foo/Cargo.toml","target":{"kind":["lib"]},"profile":{},"features":[],"filenames":[],"executable":null,"fresh":false}"#;
        let result = parse_diagnostic(json);
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_build_finished_ignored() {
        let json = r#"{"reason":"build-finished","success":true}"#;
        let result = parse_diagnostic(json);
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_invalid_json() {
        let result = parse_diagnostic("this is not json");
        assert!(result.is_none());
    }
}
```

**Step 2: Add `mod commands;` to `src/main.rs` and wire up dispatch**

In `src/main.rs`, add `mod commands;` and update the `main` function to dispatch:

```rust
// Replace the "Would run" placeholder in main():
    match command.as_str() {
        "check" | "build" | "clippy" => commands::json_command::run(&command, &args),
        "test" | "fmt" => commands::text_command::run(&command, &args),
        _ => unreachable!(), // Already validated above
    }
```

**Step 3: Create a stub for `text_command.rs`**

Create `src/commands/text_command.rs`:

```rust
use std::process::ExitCode;

pub fn run(_command: &str, _args: &[String]) -> ExitCode {
    eprintln!("text_command: not yet implemented");
    ExitCode::from(1)
}
```

**Step 4: Run unit tests to verify JSON parsing**

Run: `cargo test json_command`
Expected: All 4 tests pass

**Step 5: Smoke test against the project itself**

Run: `cargo run -- llm check`
Expected: Silent output (this project should compile cleanly), exit 0

**Step 6: Commit**

```bash
git add src/commands/ src/main.rs
git commit -m "feat: add JSON command path for check, build, clippy"
```

---

### Task 5: Text Command Path — fmt

**Files:**
- Modify: `src/commands/text_command.rs`

**Step 1: Implement the fmt handling with tests**

Replace `src/commands/text_command.rs`:

```rust
use crate::filter::strip_ansi;
use std::process::{Command, ExitCode, Stdio};

/// Run a text-based cargo command, filtering output based on success/failure.
pub fn run(command: &str, args: &[String]) -> ExitCode {
    match command {
        "fmt" => run_fmt(args),
        "test" => run_test(args),
        _ => {
            eprintln!("error: unknown text command '{}'", command);
            ExitCode::from(1)
        }
    }
}

fn which_cargo() -> Option<String> {
    std::env::var("CARGO").ok().or_else(|| {
        Command::new("which")
            .arg("cargo")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    })
}

fn run_fmt(args: &[String]) -> ExitCode {
    let cargo = match which_cargo() {
        Some(c) => c,
        None => {
            eprintln!("error: cargo not found");
            return ExitCode::from(1);
        }
    };

    let output = match Command::new(&cargo)
        .arg("fmt")
        .arg("--color=never")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: failed to run cargo fmt: {}", e);
            return ExitCode::from(1);
        }
    };

    let exit_code = output.status.code().unwrap_or(1) as u8;

    if exit_code != 0 {
        let stdout = strip_ansi(&output.stdout);
        let stderr = strip_ansi(&output.stderr);
        if !stdout.is_empty() {
            eprint!("{}", stdout);
        }
        if !stderr.is_empty() {
            eprint!("{}", stderr);
        }
    }

    ExitCode::from(exit_code)
}

fn run_test(args: &[String]) -> ExitCode {
    eprintln!("test: not yet implemented");
    let _ = args;
    ExitCode::from(1)
}
```

**Step 2: Run the project's own fmt check**

Run: `cargo run -- llm fmt -- --check`
Expected: Silent if formatted, or shows diff if not. Exit code matches.

**Step 3: Commit**

```bash
git add src/commands/text_command.rs
git commit -m "feat: add fmt command support"
```

---

### Task 6: Text Command Path — test

**Files:**
- Modify: `src/commands/text_command.rs`

**Step 1: Write the test failure extraction logic with tests**

Add to `src/commands/text_command.rs` — replace `run_test` stub and add the filtering function:

```rust
fn run_test(args: &[String]) -> ExitCode {
    let cargo = match which_cargo() {
        Some(c) => c,
        None => {
            eprintln!("error: cargo not found");
            return ExitCode::from(1);
        }
    };

    let output = match Command::new(&cargo)
        .arg("test")
        .arg("--color=never")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: failed to run cargo test: {}", e);
            return ExitCode::from(1);
        }
    };

    let exit_code = output.status.code().unwrap_or(1) as u8;

    if exit_code != 0 {
        let stdout = strip_ansi(&output.stdout);
        let stderr = strip_ansi(&output.stderr);

        let failures = extract_test_failures(&stdout);
        if !failures.is_empty() {
            eprint!("{}", failures);
        } else if !stderr.is_empty() {
            // Compilation errors — no test output, just compiler diagnostics on stderr
            eprint!("{}", stderr);
        } else if !stdout.is_empty() {
            // Fallback: something failed but we couldn't parse failure blocks
            eprint!("{}", stdout);
        }
    }

    ExitCode::from(exit_code)
}

/// Extract the failure details from cargo test output.
/// Looks for content between "failures:" markers, excluding the final "test result:" line.
fn extract_test_failures(output: &str) -> String {
    let mut result = String::new();
    let mut in_failures = false;
    let mut found_first_failures = false;

    for line in output.lines() {
        let trimmed = line.trim();

        if trimmed == "failures:" {
            if found_first_failures {
                // Second "failures:" block — the list of failed test names
                result.push_str(line);
                result.push('\n');
            }
            found_first_failures = true;
            in_failures = true;
            continue;
        }

        if in_failures && trimmed.starts_with("test result:") {
            break;
        }

        if in_failures {
            result.push_str(line);
            result.push('\n');
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_failures_with_failure_output() {
        let output = r#"
running 3 tests
test foo::test_a ... ok
test foo::test_b ... ok
test foo::test_c ... FAILED

failures:

---- foo::test_c stdout ----
thread 'foo::test_c' panicked at 'assertion failed: `(left == right)`
  left: `1`,
 right: `2`', src/foo.rs:10:9

failures:
    foo::test_c

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
"#;
        let result = extract_test_failures(output);
        assert!(result.contains("foo::test_c stdout"));
        assert!(result.contains("assertion failed"));
        assert!(result.contains("    foo::test_c"));
        assert!(!result.contains("test result:"));
        assert!(!result.contains("test foo::test_a"));
    }

    #[test]
    fn test_extract_failures_all_pass() {
        let output = r#"
running 2 tests
test foo::test_a ... ok
test foo::test_b ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
"#;
        let result = extract_test_failures(output);
        assert!(result.is_empty());
    }
}
```

**Step 2: Run unit tests**

Run: `cargo test text_command`
Expected: Both tests pass

**Step 3: Run against this project's own tests**

Run: `cargo run -- llm test`
Expected: Silent (assuming all tests pass), exit 0

**Step 4: Commit**

```bash
git add src/commands/text_command.rs
git commit -m "feat: add test command support with failure extraction"
```

---

### Task 7: Refactor — Extract Shared `which_cargo`

**Files:**
- Modify: `src/commands/json_command.rs`
- Modify: `src/commands/text_command.rs`
- Modify: `src/commands/mod.rs`

**Step 1: Move `which_cargo` to `mod.rs`**

In `src/commands/mod.rs`:

```rust
pub mod json_command;
pub mod text_command;

use std::process::Command;

pub fn which_cargo() -> Option<String> {
    std::env::var("CARGO").ok().or_else(|| {
        Command::new("which")
            .arg("cargo")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    })
}
```

**Step 2: Remove `which_cargo` from both submodules, use `super::which_cargo`**

In both `json_command.rs` and `text_command.rs`, remove the local `which_cargo` function and replace calls with `super::which_cargo()`.

**Step 3: Run all tests**

Run: `cargo test`
Expected: All tests pass

**Step 4: Commit**

```bash
git add src/commands/
git commit -m "refactor: extract shared which_cargo to commands module"
```

---

### Task 8: Integration Tests with Fixture Projects

**Files:**
- Create: `tests/integration.rs`
- Create: `tests/fixtures/clean_project/Cargo.toml`
- Create: `tests/fixtures/clean_project/src/lib.rs`
- Create: `tests/fixtures/compile_error/Cargo.toml`
- Create: `tests/fixtures/compile_error/src/lib.rs`
- Create: `tests/fixtures/with_warning/Cargo.toml`
- Create: `tests/fixtures/with_warning/src/lib.rs`
- Create: `tests/fixtures/test_failure/Cargo.toml`
- Create: `tests/fixtures/test_failure/src/lib.rs`
- Create: `tests/fixtures/bad_fmt/Cargo.toml`
- Create: `tests/fixtures/bad_fmt/src/lib.rs`
- Create: `tests/fixtures/bad_fmt/rustfmt.toml`

**Step 1: Create fixture projects**

`tests/fixtures/clean_project/Cargo.toml`:
```toml
[package]
name = "clean_project"
version = "0.1.0"
edition = "2021"
```

`tests/fixtures/clean_project/src/lib.rs`:
```rust
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add() {
        assert_eq!(add(1, 2), 3);
    }
}
```

`tests/fixtures/compile_error/Cargo.toml`:
```toml
[package]
name = "compile_error"
version = "0.1.0"
edition = "2021"
```

`tests/fixtures/compile_error/src/lib.rs`:
```rust
pub fn broken() -> i32 {
    "this is not an i32"
}
```

`tests/fixtures/with_warning/Cargo.toml`:
```toml
[package]
name = "with_warning"
version = "0.1.0"
edition = "2021"
```

`tests/fixtures/with_warning/src/lib.rs`:
```rust
pub fn example() {
    let x = 42;
}
```

`tests/fixtures/test_failure/Cargo.toml`:
```toml
[package]
name = "test_failure"
version = "0.1.0"
edition = "2021"
```

`tests/fixtures/test_failure/src/lib.rs`:
```rust
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_wrong() {
        assert_eq!(add(1, 2), 5);
    }
}
```

`tests/fixtures/bad_fmt/Cargo.toml`:
```toml
[package]
name = "bad_fmt"
version = "0.1.0"
edition = "2021"
```

`tests/fixtures/bad_fmt/src/lib.rs` (deliberately bad formatting):
```rust
pub fn    badly_formatted(   ) ->i32{
    42
}
```

`tests/fixtures/bad_fmt/rustfmt.toml`:
```toml
# Default settings are fine
```

**Step 2: Write integration tests**

`tests/integration.rs`:

```rust
use std::path::PathBuf;
use std::process::Command;

fn cargo_llm_binary() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_BIN_EXE_cargo-llm"));
    assert!(path.exists(), "binary not found at {:?}", path);
    path
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn run_cargo_llm(fixture: &str, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(cargo_llm_binary())
        .arg("llm")
        .args(args)
        .current_dir(fixture_path(fixture))
        .output()
        .expect("failed to run cargo-llm");

    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    (code, stdout, stderr)
}

#[test]
fn test_check_clean_project_silent() {
    let (code, stdout, stderr) = run_cargo_llm("clean_project", &["check"]);
    assert_eq!(code, 0);
    assert!(stdout.is_empty(), "stdout should be empty, got: {}", stdout);
    assert!(stderr.is_empty(), "stderr should be empty, got: {}", stderr);
}

#[test]
fn test_check_compile_error_shows_error() {
    let (code, _stdout, stderr) = run_cargo_llm("compile_error", &["check"]);
    assert_ne!(code, 0);
    assert!(
        stderr.contains("mismatched types") || stderr.contains("expected"),
        "stderr should contain error info, got: {}",
        stderr
    );
}

#[test]
fn test_check_warning_shows_warning() {
    let (code, _stdout, stderr) = run_cargo_llm("with_warning", &["check"]);
    // code may be 0 (warnings don't cause failure) but we should still see the warning
    let _ = code;
    assert!(
        stderr.contains("unused variable"),
        "stderr should contain warning, got: {}",
        stderr
    );
}

#[test]
fn test_test_clean_project_silent() {
    let (code, stdout, stderr) = run_cargo_llm("clean_project", &["test"]);
    assert_eq!(code, 0);
    assert!(stdout.is_empty(), "stdout should be empty, got: {}", stdout);
    assert!(stderr.is_empty(), "stderr should be empty, got: {}", stderr);
}

#[test]
fn test_test_failure_shows_details() {
    let (code, _stdout, stderr) = run_cargo_llm("test_failure", &["test"]);
    assert_ne!(code, 0);
    assert!(
        stderr.contains("test_add_wrong") || stderr.contains("assertion"),
        "stderr should contain failure info, got: {}",
        stderr
    );
}

#[test]
fn test_fmt_clean_project_silent() {
    let (code, stdout, stderr) = run_cargo_llm("clean_project", &["fmt", "--", "--check"]);
    assert_eq!(code, 0);
    assert!(stdout.is_empty(), "stdout should be empty, got: {}", stdout);
    assert!(stderr.is_empty(), "stderr should be empty, got: {}", stderr);
}

#[test]
fn test_fmt_bad_formatting_shows_diff() {
    let (code, stdout, stderr) = run_cargo_llm("bad_fmt", &["fmt", "--", "--check"]);
    assert_ne!(code, 0);
    let combined = format!("{}{}", stdout, stderr);
    assert!(
        combined.contains("badly_formatted") || combined.contains("Diff"),
        "output should contain formatting info, got stdout: {}, stderr: {}",
        stdout,
        stderr
    );
}
```

**Step 3: Run integration tests**

Run: `cargo test --test integration`
Expected: All 7 tests pass

**Step 4: Commit**

```bash
git add tests/
git commit -m "test: add integration tests with fixture projects"
```

---

### Task 9: Final Validation & Cleanup

**Files:**
- Review all files

**Step 1: Run full test suite**

Run: `cargo test`
Expected: All unit and integration tests pass

**Step 2: Run clippy on the project itself using cargo-llm**

Run: `cargo run -- llm clippy`
Expected: Silent or shows warnings to fix

**Step 3: Run fmt check using cargo-llm**

Run: `cargo run -- llm fmt -- --check`
Expected: Silent (our code should be formatted)

**Step 4: Fix any issues found in steps 2-3**

**Step 5: Final commit if any fixes were needed**

```bash
git add -A
git commit -m "chore: fix clippy and fmt issues"
```
