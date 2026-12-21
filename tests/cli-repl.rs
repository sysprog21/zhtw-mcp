// Integration tests for the interactive repl subcommand.
//
// The session is driven through a pipe, which is also the contract for
// scripted use: no prompt or banner on stdout, one answer block per input
// line, and EOF ends the session with exit 0.

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// Path to the binary under test, the same way the other CLI test files
/// derive it: cargo sets the variable with the platform suffix included.
fn binary_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_zhtw-mcp"))
}

fn run_repl(extra_args: &[&str], input: &str) -> Output {
    let bin = binary_path();
    Command::new(&bin)
        .arg("repl")
        .args(extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_remove("RUST_LOG")
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
            child.wait_with_output()
        })
        .unwrap()
}

#[test]
fn repl_answers_each_line_and_ends_at_eof() {
    let out = run_repl(&[], "這個軟件不夠好\n這個軟體很好\n");
    assert!(out.status.success(), "repl should exit 0 at EOF");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("軟件 -> 軟體"),
        "a flagged line should name the suggestion; got {stdout:?}"
    );
    assert!(
        stdout.lines().any(|line| line == "ok"),
        "a clean line should answer ok; got {stdout:?}"
    );
    assert!(
        !stdout.starts_with("> ") && !stdout.contains("\n> "),
        "a piped session should not print a prompt; got {stdout:?}"
    );
}

#[test]
fn repl_skips_empty_lines_and_quits_on_command() {
    let out = run_repl(&[], "\n:quit\n這個軟件不夠好\n");
    assert!(out.status.success(), "repl should exit 0 on :quit");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.trim().is_empty(),
        "lines after :quit should not be linted; got {stdout:?}"
    );
}

#[test]
fn repl_help_command_lists_quit() {
    let out = run_repl(&[], ":help\n");
    assert!(out.status.success(), "repl should exit 0");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(":quit"),
        ":help should list :quit; got {stdout:?}"
    );
}

#[test]
fn repl_rejects_unknown_arguments() {
    let out = run_repl(&["file.md"], "");
    assert!(
        !out.status.success(),
        "repl takes no files and should fail on one"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown repl argument"),
        "the failure should name the argument; got {stderr:?}"
    );
}

#[test]
fn repl_rejects_unknown_profile() {
    let out = run_repl(&["--profile", "nope"], "");
    assert!(!out.status.success(), "an unknown profile should fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown profile"),
        "the failure should name the profile; got {stderr:?}"
    );
}
