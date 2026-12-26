//! The recording of `oracle/recorders/kernel.php`, replayed on a
//! `MongoDB` server: the classes of the bundle's services, what the schema
//! commands print (as zenstruck/foundry's `MongoResetter` runs them), and
//! a document saved and found again. Skipped, with a note on stderr, when
//! `MONGODB_URI` is not set.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares the container (Arc)"
)]

use std::env;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_persistence::php_reflection::{ReflectionClass, read_property, write_property};
use symfony_console::input::input::Input;
use symfony_console::output::output::BufferedOutput;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_framework_bundle::console::application::Application;
use symfony_http_kernel::kernel::KernelInterface;

use crate::test_kernel::{DATA, TestKernel, USER};

/// The kernel on a database of the test's own; `None` without a server or
/// without `upstream/`.
fn boot(database: &str) -> Option<Arc<dyn KernelInterface>> {
    if env::var_os("MONGODB_URI").is_none() {
        eprintln!("skipped: MONGODB_URI is not set");
        return None;
    }
    let kernel = TestKernel::boot(database)?;
    Some(kernel)
}

/// `$kernel->getContainer()->get('test.service_container')->get($id)`.
pub fn get(container: &Arc<dyn ContainerInterface>, id: &str) -> Value {
    let get = |container: &dyn ContainerInterface, id: &str| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap_or_else(|e| panic!("get({id}): {e}"))
            .unwrap_or_else(|| panic!("get({id}): null"))
    };
    let test_container = get(&**container, "test.service_container");
    test_container
        .as_object()
        .expect("the test container")
        .call_method("get", &[Value::from(id)])
        .expect("TestContainer::get()")
        .unwrap_or_else(|e| panic!("get({id}): {e:?}"))
}

#[test]
fn services_have_the_recorded_classes() {
    let Some(kernel) = boot("bundle_services") else {
        return;
    };
    let container = kernel.get_container().unwrap();
    for service in DATA["services"].as_array().unwrap() {
        let id = service[0].as_str().unwrap();
        let value = get(&container, id);
        let class = value.as_object().expect("an object").class().to_owned();
        assert_eq!(Some(&*class), service[1].as_str(), "{id}");
    }
    kernel.shutdown().unwrap();
}

#[test]
fn schema_commands_print_what_php_prints() {
    let database = "bundle_commands";
    let Some(kernel) = boot(database) else {
        return;
    };
    let mut application = Application::new(Arc::clone(&kernel)).unwrap().into_base();
    application.set_auto_exit(false);

    for command in DATA["commands"].as_array().unwrap() {
        let line = command[0].as_str().unwrap();
        let mut input = Input::string(line).unwrap();
        let mut output = BufferedOutput::new(None, false, None);
        let code = application.run(&mut input, &mut output).unwrap();
        let display = output.fetch();

        assert_eq!(Some(code), command[1].as_i64(), "{line}: {display}");
        let expected = command[2]
            .as_str()
            .unwrap()
            .replace(" mongo.", &format!(" {database}."));
        if let Some((_, rendered)) = expected.split_once("[InvalidArgumentException]") {
            // The trace names PHP files and lines.
            let message = rendered.lines().nth(1).unwrap().trim();
            assert!(
                display.contains(message),
                "{line}: {message}\nnot in\n{display}"
            );
        } else {
            assert_eq!(display, expected, "{line}");
        }
    }
    kernel.shutdown().unwrap();
}

#[test]
fn document_is_saved_and_found_by_its_repository() {
    let Some(kernel) = boot("bundle_repository") else {
        return;
    };
    let container = kernel.get_container().unwrap();
    let registry = ManagerRegistryObject::of(&get(&container, "doctrine_mongodb")).unwrap();
    let dm = document_manager_of(registry.get_manager(None).unwrap()).unwrap();

    // new User('user-identifier')
    let user = ReflectionClass::new(USER)
        .unwrap()
        .new_instance_without_constructor()
        .unwrap();
    write_property(&*user, "id", Some(Value::from("user-identifier"))).unwrap();
    dm.persist(&user).unwrap();
    dm.flush().unwrap();
    dm.clear().unwrap();

    let repository = dm.get_repository(USER).unwrap();
    let recorded = &DATA["repository"];
    assert_eq!(Some(repository.repository_class()), recorded[0].as_str());
    let found = repository
        .find(&Value::from("user-identifier"))
        .unwrap()
        .expect("the saved document");
    let id = read_property(&*found, "id").unwrap().unwrap();
    assert!(id.identical(&Value::from(recorded[1].as_str().unwrap())));

    kernel.shutdown().unwrap();
}
