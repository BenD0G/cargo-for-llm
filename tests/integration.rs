use std::path::PathBuf;
use std::process::Command;

fn cargo_llm_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cargo-llm"))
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
    // warnings don't cause failure but should still be output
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
