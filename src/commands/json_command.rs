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

    let exit_code = status.code().unwrap_or(1).min(255) as u8;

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
