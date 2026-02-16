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

    // Split user args at "--" so we can inject --color=never as a rustfmt option.
    let separator_pos = args.iter().position(|a| a == "--");
    let (cargo_fmt_args, rustfmt_args) = match separator_pos {
        Some(pos) => (&args[..pos], &args[pos + 1..]),
        None => (args, [].as_slice()),
    };

    let output = match Command::new(&cargo)
        .arg("fmt")
        .args(cargo_fmt_args)
        .arg("--")
        .arg("--color=never")
        .args(rustfmt_args)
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

    let exit_code = output.status.code().unwrap_or(1).min(255) as u8;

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

    let exit_code = output.status.code().unwrap_or(1).min(255) as u8;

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
