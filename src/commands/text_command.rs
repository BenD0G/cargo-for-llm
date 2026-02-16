use std::process::ExitCode;

pub fn run(_command: &str, _args: &[String]) -> ExitCode {
    eprintln!("text_command: not yet implemented");
    ExitCode::from(1)
}
