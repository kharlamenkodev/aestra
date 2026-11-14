//! Integration tests exercise the public command-line response contract.

use clap::error::ErrorKind;
use sls_cli::{CommandLine, Response};

#[test]
fn classifies_help_as_a_successful_information_request() {
    assert_eq!(
        CommandLine::new(["sls", "--help"])
            .text()
            .expect_err("help stops parsing")
            .kind(),
        ErrorKind::DisplayHelp,
        "help must remain an information request rather than an argument failure",
    );
}

#[test]
fn explains_unimplemented_commands_in_help() {
    assert_eq!(
        CommandLine::new(["sls", "--help"])
            .text()
            .expect_err("help stops parsing")
            .to_string(),
        include_str!("fixtures/long-help.txt"),
        "long help must disclose the unimplemented simulation commands and TUI",
    );
}

#[test]
fn rejects_unknown_options() {
    assert_eq!(
        CommandLine::new(["sls", "--unknown-option"])
            .text()
            .expect_err("reject unknown options")
            .kind(),
        ErrorKind::UnknownArgument,
        "unknown options must not be silently accepted",
    );
}
