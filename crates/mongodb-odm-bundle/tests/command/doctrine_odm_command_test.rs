//! `DoctrineODMCommandTest`.
//!
//! PHP puts the helper in the application's helper set, which its commands
//! share; here the command gets it.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Command/DoctrineODMCommandTest.php

use php2rs_doctrine_mongodb_odm_bundle::command::set_application_document_manager;
use rstest::rstest;
use symfony_framework_bundle::console::application::Application;

use crate::kernels::command_test_kernel;
use crate::test_case::has_server;

#[rstest]
#[case(Some("command_test"))]
#[case(None)]
fn testSetApplicationManager(#[case] dm_name: Option<&str>) {
    if !has_server() {
        return;
    }
    let Some(kernel) = command_test_kernel("bundle_application_manager") else {
        return;
    };
    kernel.boot().unwrap();
    let mut application = Application::new(kernel).unwrap().into_base();
    let command = application.find("list").unwrap();
    let mut command = command.lock();
    set_application_document_manager(&mut command, dm_name).unwrap();
    let has_helper = command.get_helper_set().unwrap().has("dm");
    drop(command);

    assert!(has_helper);
}
