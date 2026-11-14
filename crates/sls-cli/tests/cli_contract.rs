//! Integration tests exercise the public command-line parser interface.

use clap::{Parser, error::ErrorKind};
use sls_cli::Cli;

#[test]
fn help_is_a_successful_information_request() {
    let error = Cli::try_parse_from(["sls", "--help"]).expect_err("help stops argument parsing");
    assert_eq!(error.kind(), ErrorKind::DisplayHelp);
    assert!(
        error
            .to_string()
            .contains("simulation commands and the TUI are not implemented")
    );
}

#[test]
fn unknown_options_are_rejected() {
    let error = Cli::try_parse_from(["sls", "--unknown-option"])
        .expect_err("unknown options must not be silently accepted");
    assert_eq!(error.kind(), ErrorKind::UnknownArgument);
}
