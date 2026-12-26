//! Port of `Doctrine\Bundle\MongoDBBundle\Repository\ContainerRepositoryFactory`.
//!
//! Fetches repositories from the container or falls back to normal
//! creation.
//!
//! `new $repositoryClassName($documentManager, $uow, $metadata)` is the
//! ODM's `DocumentRepository` of that class (a class persistence's class
//! registry declares, which extends `DocumentRepository`), as the ODM's
//! `DefaultRepositoryFactory` makes it.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Repository/ContainerRepositoryFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "the factory shares the container and the repositories it made (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_mongodb_odm::DocumentManager;
use php2rs_doctrine_mongodb_odm::mapping::class_metadata::ClassMetadata;
use php2rs_doctrine_mongodb_odm::repository::{DocumentRepository, RepositoryFactory};
use php2rs_doctrine_persistence::php_reflection;
use psr_container::ContainerInterface;

use super::{SERVICE_DOCUMENT_REPOSITORY_INTERFACE, register_classes, repository_of};
use crate::container::thrown;
use crate::dependency_injection::compiler::service_repository_compiler_pass::REPOSITORY_SERVICE_TAG;

/// The guard of a lock; a poisoned one as the panic left it.
#[expect(
    clippy::disallowed_methods,
    reason = "a panic in another thread leaves the data usable, as PHP has no poisoning"
)]
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn runtime_exception(message: String) -> Thrown {
    Thrown::new("RuntimeException", message, 0)
}

/// The repository classes of the ODM.
const KNOWN: [&str; 2] = [
    DocumentRepository::CLASS,
    DocumentRepository::DEFAULT_GRID_FS_CLASS,
];

fn is_known(class: &str) -> bool {
    KNOWN.iter().any(|known| known.eq_ignore_ascii_case(class))
}

/// A repository, with the document class and the manager it is for.
type Managed = (String, Weak<DocumentManager>, Arc<DocumentRepository>);

/// `final class ContainerRepositoryFactory implements RepositoryFactory`.
pub struct ContainerRepositoryFactory {
    container: Arc<dyn ContainerInterface>,
    managed_repositories: Mutex<Vec<Managed>>,
}

impl fmt::Debug for ContainerRepositoryFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContainerRepositoryFactory")
            .finish_non_exhaustive()
    }
}

impl ContainerRepositoryFactory {
    /// `ContainerRepositoryFactory::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Repository\\ContainerRepositoryFactory";

    /// `new ContainerRepositoryFactory($container)`: `$container` is a
    /// service locator containing the repositories.
    pub fn new(container: Arc<dyn ContainerInterface>) -> Self {
        register_classes();
        Self {
            container,
            managed_repositories: Mutex::new(Vec::new()),
        }
    }

    /// `getOrCreateRepository($documentManager, $metadata)`.
    fn get_or_create_repository(
        &self,
        document_manager: &Arc<DocumentManager>,
        metadata: Arc<ClassMetadata>,
        custom_repository_name: Option<String>,
    ) -> Result<Arc<DocumentRepository>, Thrown> {
        // `$metadata->getName() . ':' . spl_object_id($documentManager)`
        let name = metadata.name().to_owned();
        let manager = Arc::downgrade(document_manager);
        if let Some((.., repository)) = lock(&self.managed_repositories)
            .iter()
            .find(|(class, known, _)| *class == name && known.ptr_eq(&manager))
        {
            return Ok(Arc::clone(repository));
        }

        let repository_class_name = custom_repository_name
            .filter(|class| !class.is_empty())
            .unwrap_or_else(|| {
                let configuration = document_manager.get_configuration();
                if metadata.read().is_file {
                    configuration.get_default_grid_fs_repository_class_name()
                } else {
                    configuration.get_default_document_repository_class_name()
                }
                .to_owned()
            });

        // `new $repositoryClassName(...)`
        if !is_known(&repository_class_name) {
            if !php_reflection::class_exists(&repository_class_name) {
                return Err(Thrown::new(
                    "Error",
                    format!("Class \"{repository_class_name}\" not found"),
                    0,
                ));
            }
            if !KNOWN
                .iter()
                .any(|class| php_reflection::is_a(&repository_class_name, class))
            {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::getOrCreateRepository(): Return value must be of type {}, {repository_class_name} returned",
                        Self::CLASS,
                        DocumentRepository::OBJECT_REPOSITORY,
                    ),
                    0,
                ));
            }
        }

        let repository = Arc::new(DocumentRepository::with_class(
            document_manager,
            metadata,
            repository_class_name,
        ));
        lock(&self.managed_repositories).push((name, manager, Arc::clone(&repository)));
        Ok(repository)
    }
}

impl RepositoryFactory for ContainerRepositoryFactory {
    fn get_repository(
        &self,
        document_manager: &Arc<DocumentManager>,
        document_name: &str,
    ) -> Result<Arc<DocumentRepository>, Thrown> {
        let metadata = document_manager.get_class_metadata(document_name)?;
        let custom_repository_name = metadata.read().custom_repository_class_name.clone();

        if let Some(custom_repository_name) = &custom_repository_name {
            // fetch from the container
            if self.container.has(custom_repository_name.as_bytes()) {
                let repository = self
                    .container
                    .get(custom_repository_name.as_bytes())
                    .map_err(|e| thrown(&*e))?;

                return repository_of(&repository).ok_or_else(|| {
                    runtime_exception(format!(
                        "The service \"{custom_repository_name}\" must extend DocumentRepository (or a base class, like ServiceDocumentRepository)."
                    ))
                });
            }

            // if not in the container but the class/id implements the interface, throw an error
            if php_reflection::is_a(
                custom_repository_name,
                SERVICE_DOCUMENT_REPOSITORY_INTERFACE,
            ) {
                return Err(runtime_exception(format!(
                    "The \"{custom_repository_name}\" document repository implements \"{SERVICE_DOCUMENT_REPOSITORY_INTERFACE}\", but its service could not be found. Make sure the service exists and is tagged with \"{REPOSITORY_SERVICE_TAG}\"."
                )));
            }

            if !php_reflection::class_exists(custom_repository_name)
                && !is_known(custom_repository_name)
            {
                return Err(runtime_exception(format!(
                    "The \"{}\" document has a repositoryClass set to \"{custom_repository_name}\", but this is not a valid class. Check your class naming. If this is meant to be a service id, make sure this service exists and is tagged with \"{REPOSITORY_SERVICE_TAG}\".",
                    metadata.name()
                )));
            }

            // allow the repository to be created below
        }

        self.get_or_create_repository(document_manager, metadata, custom_repository_name)
    }
}
