//! `InfoDoctrineODMCommandTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Command/InfoDoctrineODMCommandTest.php

use php2rs_compatibility_tools::value::php_array;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_framework_bundle::console::application::Application;

use crate::fixtures::COMMAND_USER;
use crate::kernels::command_test_kernel;
use crate::test_case::has_server;

/// `new CommandTester($application->find('doctrine:mongodb:mapping:info'))`.
fn command_tester() -> Option<CommandTester> {
    if !has_server() {
        return None;
    }
    let kernel = command_test_kernel("bundle_info")?;
    let mut application = Application::new(kernel).unwrap().into_base();
    let command = application.find("doctrine:mongodb:mapping:info").unwrap();
    Some(CommandTester::new(command))
}

#[test]
fn testExecute() {
    let Some(mut command_tester) = command_tester() else {
        return;
    };
    command_tester
        .execute(
            php_array!["--dm" => "command_test"],
            ExecuteOptions::default(),
        )
        .unwrap();

    let output = command_tester.get_display(false).unwrap();
    assert!(
        output.contains("Found 1 documents mapped in document manager command_test"),
        "{output}"
    );
    assert!(output.contains(COMMAND_USER), "{output}");
}

#[test]
fn testExecuteWithDocumentManagerWithoutDocuments() {
    let Some(mut command_tester) = command_tester() else {
        return;
    };
    let error = command_tester
        .execute(
            php_array!["--dm" => "command_test_without_documents"],
            ExecuteOptions::default(),
        )
        .unwrap_err();
    assert!(error.to_string().contains("You do not have any mapped Doctrine MongoDB ODM documents for any of your bundles. Create a class inside the Document namespace of any of your bundles and provide mapping information for it with Attributes directly in the classes doc blocks or with XML in your bundles Resources/config/doctrine/metadata/mongodb directory"), "{error}");
}
