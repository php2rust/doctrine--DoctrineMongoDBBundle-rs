//! Port of `Doctrine\Bundle\MongoDBBundle\Form\DoctrineMongoDBExtension`:
//! the form extension.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Form/DoctrineMongoDBExtension.php

use std::fmt;
use std::sync::Arc;

use php2rs_doctrine_persistence::ManagerRegistry;
use symfony_form::abstract_extension::{AbstractExtension, ExtensionLoader};
use symfony_form::exception::Error;
use symfony_form::form_type_guesser_interface::FormTypeGuesserRef;
use symfony_form::form_type_interface::FormTypeRef;

use super::DoctrineMongoDBTypeGuesser;
use super::types::DocumentType;

/// `class DoctrineMongoDBExtension extends AbstractExtension`.
pub type DoctrineMongoDBExtension = AbstractExtension<DoctrineMongoDBLoader>;

/// The types and the guesser of [`DoctrineMongoDBExtension`].
pub struct DoctrineMongoDBLoader {
    registry: Arc<dyn ManagerRegistry>,
}

impl fmt::Debug for DoctrineMongoDBLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineMongoDBLoader")
            .finish_non_exhaustive()
    }
}

impl ExtensionLoader for DoctrineMongoDBLoader {
    fn load_types(&self) -> Result<Vec<FormTypeRef>, Error> {
        Ok(vec![Arc::new(DocumentType::new(Arc::clone(
            &self.registry,
        )))])
    }

    fn load_type_guesser(&self) -> Result<Option<FormTypeGuesserRef>, Error> {
        Ok(Some(Arc::new(DoctrineMongoDBTypeGuesser::new(Arc::clone(
            &self.registry,
        )))))
    }
}

/// `new DoctrineMongoDBExtension($registry)`.
#[must_use]
pub fn doctrine_mongodb_extension(registry: Arc<dyn ManagerRegistry>) -> DoctrineMongoDBExtension {
    AbstractExtension::new(DoctrineMongoDBLoader { registry })
}
