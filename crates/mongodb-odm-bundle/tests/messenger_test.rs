//! The Messenger worker subscriber (feature `messenger`). Upstream has no
//! test for it.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the document manager is shared (Arc)"
)]

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_doctrine_mongodb_odm_bundle::services::run_time_classes;
use symfony_dependency_injection::{ContainerBuilder, ContainerInterface as _, InvalidBehavior};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_doctrine_bridge::messenger::DoctrineClearEntityManagerWorkerSubscriber;
use symfony_event_dispatcher::dependency_injection::callable_of;

use crate::di_support::share;
use crate::test_case::{
    FORM_CATEGORY, FORM_DOCUMENT, RegistryMock, create_test_document_manager, declare_form,
    new_object, object_id,
};

#[test]
fn subscriber_clears_the_document_managers() {
    declare_form();
    let dm = create_test_document_manager("bundle_messenger", &[FORM_DOCUMENT, FORM_CATEGORY]);
    let document = new_object(FORM_DOCUMENT, vec![("id", object_id())]);
    dm.persist(&document).unwrap();
    assert!(dm.contains(&document));

    let mut container = ContainerBuilder::new();
    let classes = run_time_classes();
    assert!(
        classes
            .class(DoctrineClearEntityManagerWorkerSubscriber::CLASS)
            .unwrap()
            .methods
            .iter()
            .any(|method| method.name == "getSubscribedEvents")
    );
    container.set_class_registry(Arc::new(classes));
    let registry = ManagerRegistryObject::value(
        "Doctrine\\Bundle\\MongoDBBundle\\ManagerRegistry",
        &[],
        Arc::new(RegistryMock {
            name: "default",
            dm: Arc::clone(&dm),
        }),
        Vec::new(),
    );
    container
        .register(
            "subscriber",
            Some(DoctrineClearEntityManagerWorkerSubscriber::CLASS),
        )
        .unwrap()
        .set_public(true)
        .add_argument(registry);
    let subscriber: Value = share(container)
        .get("subscriber", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let subscriber: Arc<dyn Any + Send + Sync> = callable_of(&subscriber).unwrap();
    subscriber
        .downcast::<DoctrineClearEntityManagerWorkerSubscriber>()
        .unwrap()
        .on_worker_message_handled()
        .unwrap();

    assert!(!dm.contains(&document));
}
