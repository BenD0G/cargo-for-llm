mod commands;
mod filter;

use std::process::ExitCode;

const SUPPORTED_COMMANDS: &[&str] = &["test", "check", "build", "fmt", "clippy"];

fn resolve_command(raw_args: &[String]) -> Option<(String, Vec<String>)> {
    let mut iter = raw_args.iter();

    // Skip binary name
    iter.next()?;

    // If first arg is "llm", skip it (cargo subcommand invocation)
    let first = iter.next()?;
    if first == "llm" {
        let command = iter.next()?;
        let args: Vec<String> = iter.cloned().collect();
        Some((command.clone(), args))
    } else {
        let args: Vec<String> = iter.cloned().collect();
        Some((first.clone(), args))
    }
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().collect();
    let Some((command, args)) = resolve_command(&raw_args) else {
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

    match command.as_str() {
        "check" | "build" | "clippy" => commands::json_command::run(&command, &args),
        "test" | "fmt" => commands::text_command::run(&command, &args),
        _ => unreachable!(), // Already validated above
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(strs: &[&str]) -> Vec<String> {
        strs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_parse_cargo_llm_check() {
        let (cmd, extra) = resolve_command(&args(&["cargo-llm", "llm", "check"])).unwrap();
        assert_eq!(cmd, "check");
        assert!(extra.is_empty());
    }

    #[test]
    fn test_parse_cargo_llm_test_with_args() {
        let (cmd, extra) = resolve_command(&args(&[
            "cargo-llm",
            "llm",
            "test",
            "--",
            "--test-threads=1",
        ]))
        .unwrap();
        assert_eq!(cmd, "test");
        assert_eq!(extra, vec!["--", "--test-threads=1"]);
    }

    #[test]
    fn test_parse_direct_invocation() {
        let (cmd, extra) = resolve_command(&args(&["cargo-llm", "check", "--release"])).unwrap();
        assert_eq!(cmd, "check");
        assert_eq!(extra, vec!["--release"]);
    }

    #[test]
    fn test_parse_no_command() {
        assert!(resolve_command(&args(&["cargo-llm", "llm"])).is_none());
    }

    #[test]
    fn test_parse_binary_only() {
        assert!(resolve_command(&args(&["cargo-llm"])).is_none());
    }
}
