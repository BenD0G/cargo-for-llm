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
    let _ = args;
    eprintln!("test: not yet implemented");
    ExitCode::from(1)
}
