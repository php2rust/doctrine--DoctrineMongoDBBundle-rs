//! Port of `Doctrine\Bundle\MongoDBBundle\Repository\ServiceDocumentRepository`,
//! its `ServiceDocumentRepositoryInterface` and `ServiceRepositoryTrait`.
//!
//! An optional `DocumentRepository` base class with a simplified
//! constructor (for autowiring): it gets the `doctrine_mongodb` registry
//! and the document class, and finds the document manager of the class.
//!
//! Rust difference: the ODM's `DocumentRepository` is a struct, not a class
//! to extend, so the constructors give a `DocumentRepository` of the
//! repository class. [`super::RepositoryObject::value`] makes the service.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Repository/ServiceDocumentRepository.php
//! Upstream: doctrine/mongodb-odm-bundle src/Repository/ServiceDocumentRepositoryInterface.php
//! Upstream: doctrine/mongodb-odm-bundle src/Repository/ServiceRepositoryTrait.php

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_mongodb_odm::repository::DocumentRepository;
use php2rs_doctrine_persistence::ManagerRegistry;

use super::register_classes;

/// `Doctrine\Bundle\MongoDBBundle\Repository\ServiceDocumentRepositoryInterface`:
/// signals that a repository should be loaded from the container.
pub const SERVICE_DOCUMENT_REPOSITORY_INTERFACE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Repository\\ServiceDocumentRepositoryInterface";

/// `class ServiceDocumentRepository extends DocumentRepository implements
/// ServiceDocumentRepositoryInterface`: its constructors.
#[derive(Debug, Clone, Copy)]
pub struct ServiceDocumentRepository;

impl ServiceDocumentRepository {
    /// `ServiceDocumentRepository::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Repository\\ServiceDocumentRepository";

    /// `new ServiceDocumentRepository($registry, $documentClass)`.
    pub fn create(
        registry: &dyn ManagerRegistry,
        document_class: &str,
    ) -> Result<DocumentRepository, Thrown> {
        Self::with_class(registry, document_class, Self::CLASS)
    }

    /// `parent::__construct($registry, $documentClass)` in the subclass
    /// `class`.
    pub fn with_class(
        registry: &dyn ManagerRegistry,
        document_class: &str,
        class: &str,
    ) -> Result<DocumentRepository, Thrown> {
        register_classes();
        let Some(manager) = registry.get_manager_for_class(document_class)? else {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "Could not find the document manager for class \"{document_class}\". Check your Doctrine configuration to make sure it is configured to load this document’s metadata."
                ),
                0,
            ));
        };
        let Some(manager) = document_manager_of(manager) else {
            return Err(Thrown::new(
                "AssertionError",
                "assert($manager instanceof DocumentManager || $manager === null)",
                1,
            ));
        };

        let metadata = manager.get_class_metadata(document_class)?;
        Ok(DocumentRepository::with_class(
            &manager,
            metadata,
            class.to_owned(),
        ))
    }
}
