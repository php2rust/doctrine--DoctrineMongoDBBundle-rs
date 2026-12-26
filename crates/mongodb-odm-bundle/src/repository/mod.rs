//! Port of `Doctrine\Bundle\MongoDBBundle\Repository`: the repository
//! factory that fetches repositories from the container, and the base
//! class of repository services.
//!
//! A repository service is a PHP object in the container, a
//! [`RepositoryObject`]: an ODM `DocumentRepository`, of
//! `DocumentRepository` or of a class that extends it.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a repository is shared by the container, the factory and the document manager (Arc), as PHP shares objects"
)]

pub mod container_repository_factory;
pub mod service_document_repository;
pub mod service_grid_fs_repository;

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_doctrine_mongodb_odm::repository::DocumentRepository;
use php2rs_doctrine_persistence::ObjectRepository;
use php2rs_doctrine_persistence::php_reflection::{self, ClassInfo, register_class};
use symfony_doctrine_bridge::form::values::ObjectRepositoryObject;

pub use self::container_repository_factory::ContainerRepositoryFactory;
pub use self::service_document_repository::{
    SERVICE_DOCUMENT_REPOSITORY_INTERFACE, ServiceDocumentRepository,
};
pub use self::service_grid_fs_repository::ServiceGridFSRepository;
use crate::form::values::QueryBuilderObject;

/// Declares the interface and the classes in persistence's class registry
/// (`class_exists()`, `is_a()`), once. The ODM declares no
/// `DocumentRepository` there: `is_a()` follows the parent's name.
pub fn register_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_class(ClassInfo::interface(SERVICE_DOCUMENT_REPOSITORY_INTERFACE));
        register_class(
            ClassInfo::class(ServiceDocumentRepository::CLASS)
                .extends(DocumentRepository::CLASS)
                .implements(SERVICE_DOCUMENT_REPOSITORY_INTERFACE),
        );
        register_class(
            ClassInfo::class(ServiceGridFSRepository::CLASS)
                .extends(DocumentRepository::DEFAULT_GRID_FS_CLASS)
                .implements(SERVICE_DOCUMENT_REPOSITORY_INTERFACE),
        );
    });
}

/// An ODM `DocumentRepository` as a PHP object of its class, with
/// `createQueryBuilder()` and the methods of an `ObjectRepository`.
#[derive(Debug)]
pub struct RepositoryObject(Arc<DocumentRepository>);

impl RepositoryObject {
    /// The repository as a value.
    #[must_use]
    pub fn value(repository: Arc<DocumentRepository>) -> Value {
        Value::new_object(Self(repository))
    }
}

impl PhpObject for RepositoryObject {
    fn class(&self) -> &str {
        self.0.repository_class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            DocumentRepository::CLASS,
            DocumentRepository::OBJECT_REPOSITORY,
            "Doctrine\\Common\\Collections\\Selectable",
        ]
        .iter()
        .any(|known| known.eq_ignore_ascii_case(class))
            || php_reflection::is_a(self.class(), class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("createQueryBuilder") {
            return Some(self.0.create_query_builder().map(QueryBuilderObject::value));
        }
        let repository: Arc<dyn ObjectRepository> = self.0.clone();
        ObjectRepositoryObject::value(repository)
            .as_object()?
            .call_method(name, arguments)
    }
}

/// `$value instanceof DocumentRepository ? $value : null`.
#[must_use]
pub fn repository_of(value: &Value) -> Option<Arc<DocumentRepository>> {
    value
        .as_object()?
        .downcast_ref::<RepositoryObject>()
        .map(|repository| Arc::clone(&repository.0))
}
