//! `LoadDataFixturesDoctrineODMCommandTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Command/LoadDataFixturesDoctrineODMCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_framework_bundle::console::application::Application;

use crate::kernels::command_test_kernel;
use crate::test_case::has_server;

const LOADING_USER: &str = "loading Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\CommandBundle\\DataFixtures\\UserFixtures";
const LOADING_OTHER: &str = "loading Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\CommandBundle\\DataFixtures\\OtherFixtures";

/// What `doctrine:mongodb:fixtures:load` displays; `None` without a
/// server.
fn display(database: &'static str, input: PhpArray, interactive: Option<bool>) -> Option<String> {
    if !has_server() {
        return None;
    }
    let kernel = command_test_kernel(database)?;
    let mut application = Application::new(kernel).unwrap().into_base();
    let command = application.find("doctrine:mongodb:fixtures:load").unwrap();
    let mut command_tester = CommandTester::new(command);
    let options = ExecuteOptions {
        interactive,
        ..ExecuteOptions::default()
    };
    command_tester.execute(input, options).unwrap();
    Some(command_tester.get_display(false).unwrap())
}

#[test]
fn testIsInteractiveByDefault() {
    let Some(output) = display("bundle_load_default", PhpArray::new(), None) else {
        return;
    };
    assert!(
        output.contains("Careful, database will be purged. Do you want to continue (y/N) ?"),
        "{output}"
    );
}

#[test]
fn testGroup() {
    let input = php_array!["--group" => php_array!["test_group"]];
    let Some(output) = display("bundle_load_group", input, Some(false)) else {
        return;
    };
    assert!(output.contains(LOADING_USER), "{output}");
    assert!(!output.contains(LOADING_OTHER), "{output}");
}

#[test]
fn testNonExistingGroup() {
    let input = php_array!["--group" => php_array!["non_existing_group"]];
    let Some(output) = display("bundle_load_no_group", input, Some(false)) else {
        return;
    };
    assert!(
        output.contains("Could not find any fixture services to load in the groups"),
        "{output}"
    );
    assert!(output.contains("(non_existing_group)"), "{output}");
}

#[test]
fn testExecute() {
    let Some(output) = display("bundle_load", PhpArray::new(), Some(false)) else {
        return;
    };
    for expected in ["purging database", LOADING_USER, LOADING_OTHER] {
        assert!(output.contains(expected), "{output}");
    }
}

#[test]
fn testExecutePurgeWithDelete() {
    let input = php_array!["--purge-with-delete" => true];
    let Some(output) = display("bundle_load_delete", input, Some(false)) else {
        return;
    };
    for expected in ["purging database", LOADING_USER, LOADING_OTHER] {
        assert!(output.contains(expected), "{output}");
    }
}
