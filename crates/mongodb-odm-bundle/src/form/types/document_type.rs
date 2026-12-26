//! Port of `Doctrine\Bundle\MongoDBBundle\Form\Type\DocumentType`: the form
//! type for a MongoDB document.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Form/Type/DocumentType.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_persistence::{ManagerRegistry, ObjectManager};
use symfony_doctrine_bridge::form::choice_list::EntityLoaderRef;
use symfony_doctrine_bridge::form::types::doctrine_type::{DoctrineType, DoctrineTypeLoader};
use symfony_doctrine_bridge::form::values::{ObjectManagerObject, ObjectRepositoryObject};
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::{Error as ResolverError, OptionClosure, OptionsResolver};

use crate::form::choice_list::MongoDBQueryBuilderLoader;
use crate::repository::RepositoryObject;
use crate::services::DocumentManagerObject;

/// The ODM methods of `DocumentType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DocumentTypeLoader;

impl DocumentTypeLoader {
    /// `$manager->getRepository($class)` as a PHP object.
    ///
    /// # Errors
    ///
    /// What the manager throws.
    pub fn repository(manager: &Arc<dyn ObjectManager>, class: &str) -> Result<Value, Error> {
        document_manager_of(Arc::clone(manager))
            .map_or_else(
                || {
                    manager
                        .get_repository(class)
                        .map(ObjectRepositoryObject::value)
                },
                |dm| dm.get_repository(class).map(RepositoryObject::value),
            )
            .map_err(Error::php)
    }
}

impl DoctrineTypeLoader for DocumentTypeLoader {
    fn get_loader(
        &self,
        manager: &Arc<dyn ObjectManager>,
        query_builder: &Value,
        class: &str,
    ) -> Result<EntityLoaderRef, Error> {
        Ok(Arc::new(MongoDBQueryBuilderLoader::from_value(
            query_builder,
            manager,
            class,
        )?))
    }

    fn get_repository(
        &self,
        manager: &Arc<dyn ObjectManager>,
        class: &str,
    ) -> Result<Value, Error> {
        Self::repository(manager, class)
    }
}

/// `class DocumentType extends DoctrineType`.
#[derive(Debug, Clone)]
pub struct DocumentType {
    parent: DoctrineType<DocumentTypeLoader>,
    normalizer: Normalizer,
}

/// The registry, for the normalizer of the `em` option.
#[derive(Clone)]
struct Normalizer(Arc<dyn ManagerRegistry>);

impl fmt::Debug for Normalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Normalizer").finish_non_exhaustive()
    }
}

fn thrown(e: Thrown) -> ResolverError {
    ResolverError::other(e.class, e.message)
}

fn resolver_error(e: &ResolverError) -> Error {
    Error::php(Thrown::new(e.class().name(), e.message().clone(), 0))
}

/// `(string) $value`, lossy.
fn string(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// `$value instanceof ObjectManager ? $value : null`, as the object that
/// the parent type reads.
fn manager_value(value: &Value) -> Option<Value> {
    if ObjectManagerObject::manager_of(value).is_some() {
        return Some(value.clone());
    }
    let dm: Arc<dyn ObjectManager> = DocumentManagerObject::of(value)?;
    Some(ObjectManagerObject::value(&dm))
}

impl Normalizer {
    fn normalize(&self, options: &OptionsResolver, manager: Value) -> Result<Value, ResolverError> {
        let document_manager = options.offset_get("document_manager")?;
        if !document_manager.is_null() && manager.is_truthy() {
            return Err(ResolverError::other(
                "InvalidArgumentException",
                "You cannot set both an \"em\" and \"document_manager\" option.",
            ));
        }

        let manager = if document_manager.is_truthy() {
            document_manager
        } else {
            manager
        };

        if manager.is_null() {
            let class = string(&options.offset_get("class")?).unwrap_or_default();
            return Ok(self
                .0
                .get_manager_for_class(&class)
                .map_err(thrown)?
                .map_or(Value::Null, |manager| ObjectManagerObject::value(&manager)));
        }

        if let Some(manager) = manager_value(&manager) {
            return Ok(manager);
        }

        self.0
            .get_manager(string(&manager).as_deref())
            .map(|manager| ObjectManagerObject::value(&manager))
            .map_err(thrown)
    }
}

impl DocumentType {
    /// `DocumentType::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\Form\\Type\\DocumentType";

    /// `new DocumentType($registry)`.
    pub fn new(registry: Arc<dyn ManagerRegistry>) -> Self {
        Self {
            parent: DoctrineType::new(Arc::clone(&registry), DocumentTypeLoader),
            normalizer: Normalizer(registry),
        }
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.parent.reset();
    }
}

impl FormTypeInterface for DocumentType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn get_parent(&self) -> Option<String> {
        self.parent.get_parent()
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        self.parent.build_form(builder, options)
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        self.parent.configure_options(resolver)?;

        let normalizer = self.normalizer.clone();
        let normalizer =
            OptionClosure::new(move |options, manager| normalizer.normalize(options, manager));

        resolver
            .set_default("document_manager", Value::Null)
            .and_then(|resolver| resolver.set_normalizer("em", normalizer))
            .and_then(|resolver| {
                resolver.set_allowed_types(
                    "document_manager",
                    ["null", "string", "Doctrine\\ODM\\MongoDB\\DocumentManager"],
                )
            })
            .map(|_| ())
            .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "document".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
