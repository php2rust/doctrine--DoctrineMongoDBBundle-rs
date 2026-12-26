//! The `mongodb` user provider of the security extension (feature
//! `security-bundle`). Upstream has no test for it.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the extension and the registry are shared (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_doctrine_mongodb_odm_bundle::DoctrineMongoDBBundle;
use php2rs_doctrine_mongodb_odm_bundle::services::run_time_classes;
use symfony_config::composer::set_installed_versions;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{ContainerBuilder, ContainerInterface as _, InvalidBehavior};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_doctrine_bridge::security::user::entity_user_provider::ENTITY_USER_PROVIDER;
use symfony_security_bundle::dependency_injection::SecurityExtension;
use symfony_security_bundle::services::user_provider_of;

use crate::di_support::share;
use crate::test_case::{
    Collections, FORM_CATEGORY, FORM_DOCUMENT, RegistryMock, create_test_document_manager,
    declare_form, has_server, new_object, object_id,
};

#[test]
fn security_extension_gets_the_mongodb_provider() {
    set_installed_versions([("symfony/security-bundle", Some("8.1.15.0"))]);
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();
    container.register_extension(Arc::new(SecurityExtension::new()));
    DoctrineMongoDBBundle::new().build(&mut container).unwrap();

    container
        .load_from_extension(
            "security",
            Some(php_array![
                "providers" => php_array![
                    "users" => php_array![
                        "mongodb" => php_array!["class" => FORM_DOCUMENT, "property" => "name"],
                    ],
                ],
                "firewalls" => php_array!["main" => php_array!["security" => false]],
            ]),
        )
        .unwrap();
    let configs = container.get_extension_config("security");
    container
        .get_extension("security")
        .unwrap()
        .load(&configs, &mut container)
        .unwrap();

    let definition = container
        .get_definition("security.user.provider.concrete.users")
        .unwrap();
    assert_eq!(
        Some("doctrine_mongodb.odm.security.user.provider"),
        definition.parent().as_deref()
    );
    assert_eq!(
        [Value::from(FORM_DOCUMENT), Value::from("name"), Value::Null].as_slice(),
        definition.arguments().values().cloned().collect::<Vec<_>>()
    );
}

#[test]
fn provider_loads_a_document() {
    if !has_server() {
        return;
    }
    declare_form();
    let dm = create_test_document_manager("bundle_security", &[FORM_DOCUMENT, FORM_CATEGORY]);
    let _collections = Collections::drop_at_end(&dm, &[FORM_DOCUMENT]);
    dm.persist(&new_object(
        FORM_DOCUMENT,
        vec![("id", object_id()), ("name", "alice".into())],
    ))
    .unwrap();
    dm.flush().unwrap();

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(run_time_classes()));
    let registry = ManagerRegistryObject::value(
        "Doctrine\\Bundle\\MongoDBBundle\\ManagerRegistry",
        &[],
        Arc::new(RegistryMock {
            name: "default",
            dm,
        }),
        Vec::new(),
    );
    let definition = container
        .register("users", Some(ENTITY_USER_PROVIDER))
        .unwrap();
    definition.set_public(true);
    for argument in [
        registry,
        Value::from(FORM_DOCUMENT),
        Value::from("name"),
        Value::from("default"),
    ] {
        definition.add_argument(argument);
    }

    let users = share(container)
        .get("users", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let users = user_provider_of(&users).unwrap();
    assert!(users.supports_class(FORM_DOCUMENT));
    let user = users.load_user_by_identifier("alice").unwrap();
    assert_eq!(FORM_DOCUMENT, user.class());
    let error = users.load_user_by_identifier("bob").unwrap_err();
    assert_eq!("User \"bob\" not found.", error.message);
}
