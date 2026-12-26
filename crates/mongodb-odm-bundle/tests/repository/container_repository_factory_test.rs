//! `ContainerRepositoryFactoryTest`, with its `StubRepository` and
//! `StubServiceRepository` (classes that extend `DocumentRepository`, the
//! second implementing `ServiceDocumentRepositoryInterface`).
//!
//! `new StubRepository($dm, $uow, $metadata)` is the ODM's
//! `DocumentRepository` of that class, as the container holds it
//! ([`RepositoryObject`]). The mocked document manager is a real one (no
//! server is asked) whose metadata factory holds the test's metadata.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Repository/ContainerRepositoryFactoryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the factory, the container and the test share the repositories (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_doctrine_mongodb_odm::DocumentManager;
use php2rs_doctrine_mongodb_odm::mapping::class_metadata::ClassMetadata;
use php2rs_doctrine_mongodb_odm::repository::{DocumentRepository, RepositoryFactory as _};
use php2rs_doctrine_mongodb_odm_bundle::repository::{
    ContainerRepositoryFactory, RepositoryObject, SERVICE_DOCUMENT_REPOSITORY_INTERFACE,
};
use php2rs_doctrine_persistence::mapping::AbstractClassMetadataFactory as _;
use php2rs_doctrine_persistence::php_reflection::{ClassInfo, register_class};
use symfony_dependency_injection::Container;

const STUB_REPOSITORY: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Repository\\StubRepository";
const STUB_SERVICE_REPOSITORY: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Repository\\StubServiceRepository";
const COOL_DOCUMENT: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Repository\\CoolDocument";
const BORING_DOCUMENT: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Repository\\BoringDocument";
const CUSTOM_NORMAL_REPO_DOCUMENT: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Repository\\CustomNormalRepoDocument";

/// `createContainer($services)`.
fn create_container(services: Vec<(&str, Value)>) -> Arc<Container> {
    let container = Container::new(None);
    for (id, service) in services {
        container.set(id, Some(service)).unwrap();
    }
    container
}

/// `createDocumentManager($documentRepositoryClasses)`.
fn create_document_manager(
    document_repository_classes: &[(&str, Option<&str>)],
) -> Arc<DocumentManager> {
    register_class(ClassInfo::class(STUB_REPOSITORY).extends(DocumentRepository::CLASS));
    register_class(
        ClassInfo::class(STUB_SERVICE_REPOSITORY)
            .extends(DocumentRepository::CLASS)
            .implements(SERVICE_DOCUMENT_REPOSITORY_INTERFACE),
    );
    let dm = DocumentManager::create(None, None, None).unwrap();
    for &(document_class, document_repository_class) in document_repository_classes {
        register_class(ClassInfo::class(document_class));
        let metadata = ClassMetadata::new(document_class).unwrap();
        metadata.write().custom_repository_class_name =
            document_repository_class.map(str::to_owned);
        dm.get_metadata_factory()
            .set_metadata_for(document_class, Arc::new(metadata));
    }
    dm
}

/// `expectException(RuntimeException::class)` and
/// `expectExceptionMessage($message)`.
fn assert_runtime_exception<T>(result: Result<T, Thrown>, message: &str) {
    let Err(error) = result else {
        panic!("RuntimeException expected");
    };
    assert_eq!(error.class, "RuntimeException");
    assert_eq!(error.message.to_string_lossy(), message);
}

#[test]
fn testGetRepositoryReturnsService() {
    let dm = create_document_manager(&[(COOL_DOCUMENT, Some("my_repo"))]);
    let repo = Arc::new(DocumentRepository::with_class(
        &dm,
        Arc::new(ClassMetadata::new(COOL_DOCUMENT).unwrap()),
        STUB_REPOSITORY.to_owned(),
    ));
    let container = create_container(vec![(
        "my_repo",
        RepositoryObject::value(Arc::clone(&repo)),
    )]);

    let factory = ContainerRepositoryFactory::new(container);
    assert!(Arc::ptr_eq(
        &repo,
        &factory.get_repository(&dm, COOL_DOCUMENT).unwrap()
    ));
}

#[test]
fn testGetRepositoryReturnsDocumentRepository() {
    let container = create_container(Vec::new());
    let dm = create_document_manager(&[(BORING_DOCUMENT, None)]);

    let factory = ContainerRepositoryFactory::new(container);
    let actual_repo = factory.get_repository(&dm, BORING_DOCUMENT).unwrap();
    assert_eq!(actual_repo.repository_class(), DocumentRepository::CLASS);
    // test the same instance is returned
    assert!(Arc::ptr_eq(
        &actual_repo,
        &factory.get_repository(&dm, BORING_DOCUMENT).unwrap()
    ));
}

#[test]
fn testCustomRepositoryIsReturned() {
    let container = create_container(Vec::new());
    let dm = create_document_manager(&[(CUSTOM_NORMAL_REPO_DOCUMENT, Some(STUB_REPOSITORY))]);

    let factory = ContainerRepositoryFactory::new(container);
    let actual_repo = factory
        .get_repository(&dm, CUSTOM_NORMAL_REPO_DOCUMENT)
        .unwrap();
    assert_eq!(actual_repo.repository_class(), STUB_REPOSITORY);
    // test the same instance is returned
    assert!(Arc::ptr_eq(
        &actual_repo,
        &factory
            .get_repository(&dm, CUSTOM_NORMAL_REPO_DOCUMENT)
            .unwrap()
    ));
}

#[test]
fn testServiceRepositoriesMustExtendDocumentRepository() {
    let container = create_container(vec![(
        "my_repo",
        Value::new_object(StdClass::from_array(PhpArray::new())),
    )]);
    let dm = create_document_manager(&[(COOL_DOCUMENT, Some("my_repo"))]);

    let factory = ContainerRepositoryFactory::new(container);
    assert_runtime_exception(
        factory.get_repository(&dm, COOL_DOCUMENT),
        "The service \"my_repo\" must extend DocumentRepository (or a base class, like ServiceDocumentRepository).",
    );
}

#[test]
fn testRepositoryMatchesServiceInterfaceButServiceNotFound() {
    let container = create_container(Vec::new());
    let dm = create_document_manager(&[(COOL_DOCUMENT, Some(STUB_SERVICE_REPOSITORY))]);

    let factory = ContainerRepositoryFactory::new(container);
    assert_runtime_exception(
        factory.get_repository(&dm, COOL_DOCUMENT),
        &format!(
            "The \"{STUB_SERVICE_REPOSITORY}\" document repository implements \"{SERVICE_DOCUMENT_REPOSITORY_INTERFACE}\", but its service could not be found. Make sure the service exists and is tagged with \"doctrine_mongodb.odm.repository_service\"."
        ),
    );
}

#[test]
fn testCustomRepositoryIsNotAValidClass() {
    let container = create_container(Vec::new());
    let dm = create_document_manager(&[(COOL_DOCUMENT, Some("not_a_real_class"))]);

    let factory = ContainerRepositoryFactory::new(container);
    assert_runtime_exception(
        factory.get_repository(&dm, COOL_DOCUMENT),
        &format!(
            "The \"{COOL_DOCUMENT}\" document has a repositoryClass set to \"not_a_real_class\", but this is not a valid class. Check your class naming. If this is meant to be a service id, make sure this service exists and is tagged with \"doctrine_mongodb.odm.repository_service\"."
        ),
    );
}
