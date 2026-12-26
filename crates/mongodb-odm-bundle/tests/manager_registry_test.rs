//! `ManagerRegistryTest`. `DocumentManagerStub` (a document manager whose
//! `clear()` counts) is an object manager of the test; the container is
//! the compiled builder (upstream dumps it to PHP and runs the dump).
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/ManagerRegistryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container and the registry share the managers (Arc)"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Object, Thrown, Value, php_array};
use php2rs_doctrine_mongodb_odm_bundle::ManagerRegistry;
use php2rs_doctrine_persistence::mapping::{ClassMetadata, ClassMetadataFactory};
use php2rs_doctrine_persistence::{ObjectManager, ObjectRepository};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata as ContainerClass, ClassRegistry,
};
use symfony_dependency_injection::container_interface::{ContainerProtected, InvalidBehavior};
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;

use crate::di_support::share;

const DOCUMENT_MANAGER_STUB: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\DocumentManagerStub";

/// `DocumentManagerStub::$clearCount`.
static CLEAR_COUNT: AtomicUsize = AtomicUsize::new(0);

/// `class DocumentManagerStub extends DocumentManager`.
struct DocumentManagerStub;

impl ObjectManager for DocumentManagerStub {
    fn find(&self, _: &str, _: &Value) -> Result<Option<Object>, Thrown> {
        Ok(None)
    }

    fn persist(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn remove(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn clear(&self) -> Result<(), Thrown> {
        CLEAR_COUNT.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn detach(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn refresh(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn flush(&self) -> Result<(), Thrown> {
        Ok(())
    }

    fn get_repository(&self, _: &str) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        panic!("getRepository() is not expected")
    }

    fn get_class_metadata(&self, _: &str) -> Result<Arc<dyn ClassMetadata>, Thrown> {
        panic!("getClassMetadata() is not expected")
    }

    fn get_metadata_factory(&self) -> Arc<dyn ClassMetadataFactory> {
        panic!("getMetadataFactory() is not expected")
    }

    fn initialize_object(&self, _: &Object) -> Result<(), Thrown> {
        Ok(())
    }

    fn is_uninitialized_object(&self, _: &Value) -> bool {
        false
    }

    fn contains(&self, _: &Object) -> bool {
        false
    }
}

/// `$container->get($id)->flush()`.
fn flush(container: &Arc<dyn ContainerProtected>, id: &str) {
    let service = container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let manager = initialize_lazy_object(&service).unwrap();
    ObjectManagerObject::manager_of(&manager)
        .expect("an object manager")
        .flush()
        .unwrap();
}

#[test]
fn testReset() {
    let mut classes = ClassRegistry::new();
    classes.add_class(ContainerClass::interface(
        "Doctrine\\Persistence\\ObjectManager",
    ));
    classes.add_class(
        ContainerClass::class(DOCUMENT_MANAGER_STUB)
            .with_interfaces(&["Doctrine\\Persistence\\ObjectManager"])
            .with_constructor(|_| {
                let manager: Arc<dyn ObjectManager> = Arc::new(DocumentManagerStub);
                Ok(ObjectManagerObject::value(&manager))
            }),
    );
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(classes));
    container
        .register("manager.default", Some(DOCUMENT_MANAGER_STUB))
        .unwrap()
        .set_public(true);
    container
        .register("manager.lazy", Some(DOCUMENT_MANAGER_STUB))
        .unwrap()
        .set_public(true)
        .set_lazy(true)
        .add_tag(
            "proxy",
            php_array!["interface" => "Doctrine\\Persistence\\ObjectManager"],
        );
    container.compile(false).unwrap();
    let container: Arc<dyn ContainerProtected> = share(container);

    let repository = ManagerRegistry::new(
        "MongoDB",
        Vec::new(),
        vec![
            ("default".to_owned(), "manager.default".to_owned()),
            ("lazy".to_owned(), "manager.lazy".to_owned()),
        ],
        "",
        "",
        "",
        Arc::clone(&container),
    );

    repository.reset().unwrap();

    // Service was not initialized, so reset should not be called
    assert_eq!(CLEAR_COUNT.load(Ordering::SeqCst), 0);

    // The lazy service is reinitialized instead of being cleared
    flush(&container, "manager.lazy");
    repository.reset().unwrap();
    assert_eq!(CLEAR_COUNT.load(Ordering::SeqCst), 0);

    // The default service is cleared when initialized
    flush(&container, "manager.default");
    repository.reset().unwrap();
    assert_eq!(CLEAR_COUNT.load(Ordering::SeqCst), 1);
}
