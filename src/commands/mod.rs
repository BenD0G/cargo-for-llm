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
