//! End-to-end smoke tests launch the real executable in isolated project folders.
//! These checks cover process behavior, not an unimplemented server or TUI.

mod commits;
mod fixtures;
#[cfg(unix)]
mod pipeline;
#[cfg(unix)]
mod pipeline_fixture;

use std::process::Command;

#[test]
fn opens_in_a_fresh_project_and_explains_scaffold_status() {
    let project = tempfile::tempdir().expect("create isolated project directory");
    let output = Command::new(env!("CARGO_BIN_EXE_sls"))
        .current_dir(project.path())
        .output()
        .expect("launch sls executable");

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).expect("help is UTF-8");
    assert!(stdout.contains("5G NR system-level simulator"));
    assert!(stdout.contains("not implemented yet"));
    assert_eq!(
        std::fs::read_dir(project.path())
            .expect("read project")
            .count(),
        0
    );
}

#[test]
fn version_is_available_outside_the_repository() {
    let project = tempfile::tempdir().expect("create isolated project directory");
    let output = Command::new(env!("CARGO_BIN_EXE_sls"))
        .current_dir(project.path())
        .arg("--version")
        .output()
        .expect("launch sls executable");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout)
            .expect("version is UTF-8")
            .trim(),
        format!("sls {}", env!("CARGO_PKG_VERSION")),
    );
}

#[test]
fn unsupported_options_exit_unsuccessfully() {
    let project = tempfile::tempdir().expect("create isolated project directory");
    let output = Command::new(env!("CARGO_BIN_EXE_sls"))
        .current_dir(project.path())
        .arg("--unknown-option")
        .output()
        .expect("launch sls executable");

    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8(output.stderr)
            .expect("error is UTF-8")
            .contains("--unknown-option")
    );
}
