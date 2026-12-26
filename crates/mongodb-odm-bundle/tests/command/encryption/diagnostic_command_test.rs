//! `DiagnosticCommandTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Command/Encryption/DiagnosticCommandTest.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_framework_bundle::console::application::Application;

use crate::kernels::command_test_kernel;
use crate::test_case::has_server;

#[test]
fn testExecute() {
    if !has_server() {
        return;
    }
    let Some(kernel) = command_test_kernel("bundle_diagnostic") else {
        return;
    };
    let mut application = Application::new(kernel).unwrap().into_base();
    let command = application
        .find("doctrine:mongodb:encryption:diagnostic")
        .unwrap();
    let mut command_tester = CommandTester::new(command);
    command_tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    let output = command_tester.get_display(false).unwrap();
    for expected in [
        "MongoDB extension loaded",
        "mongocryptd",
        "Connection: default",
        "Auto encryption is not enabled for this connection.",
    ] {
        assert!(output.contains(expected), "{expected}\nnot in\n{output}");
    }
}
