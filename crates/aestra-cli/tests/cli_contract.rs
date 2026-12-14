//! Integration tests exercise the public command-line response contract.

use aestra_cli::{CommandLine, Invocation};
use clap::error::ErrorKind;

#[test]
fn classifies_help_as_a_successful_information_request() {
    assert_eq!(
        CommandLine::new(["aestra", "--help"])
            .action()
            .expect_err("help stops parsing")
            .kind(),
        ErrorKind::DisplayHelp,
        "help must remain an information request rather than an argument failure",
    );
}

#[test]
fn explains_the_browser_surface_in_help() {
    assert_eq!(
        CommandLine::new(["aestra", "--help"])
            .action()
            .expect_err("help stops parsing")
            .to_string(),
        include_str!("fixtures/long-help.txt"),
        "long help must describe the retained browser surface",
    );
}

#[test]
fn rejects_unknown_options() {
    assert_eq!(
        CommandLine::new(["aestra", "--unknown-option"])
            .action()
            .expect_err("reject unknown options")
            .kind(),
        ErrorKind::UnknownArgument,
        "unknown options must not be silently accepted",
    );
}
