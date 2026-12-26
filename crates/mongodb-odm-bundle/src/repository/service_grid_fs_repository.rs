//! Port of `Doctrine\Bundle\MongoDBBundle\Repository\ServiceGridFSRepository`.
//!
//! An optional `GridFSRepository` base class with a simplified constructor
//! (for autowiring), as
//! [`ServiceDocumentRepository`](super::ServiceDocumentRepository) is for
//! documents.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Repository/ServiceGridFSRepository.php

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_mongodb_odm::repository::DocumentRepository;
use php2rs_doctrine_persistence::ManagerRegistry;

use super::ServiceDocumentRepository;

/// `class ServiceGridFSRepository extends DefaultGridFSRepository
/// implements ServiceDocumentRepositoryInterface`: its constructors.
#[derive(Debug, Clone, Copy)]
pub struct ServiceGridFSRepository;

impl ServiceGridFSRepository {
    /// `ServiceGridFSRepository::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Repository\\ServiceGridFSRepository";

    /// `new ServiceGridFSRepository($registry, $documentClass)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when no document manager has the class.
    pub fn create(
        registry: &dyn ManagerRegistry,
        document_class: &str,
    ) -> Result<DocumentRepository, Thrown> {
        Self::with_class(registry, document_class, Self::CLASS)
    }

    /// `parent::__construct($registry, $documentClass)` in the subclass
    /// `class`.
    ///
    /// # Errors
    ///
    /// `LogicException` when no document manager has the class.
    pub fn with_class(
        registry: &dyn ManagerRegistry,
        document_class: &str,
        class: &str,
    ) -> Result<DocumentRepository, Thrown> {
        ServiceDocumentRepository::with_class(registry, document_class, class)
    }
}
