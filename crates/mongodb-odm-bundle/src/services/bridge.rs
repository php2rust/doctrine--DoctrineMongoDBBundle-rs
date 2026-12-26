//! The form and validator services: the document form type and its type
//! guesser, and the bridge's unique validator and object initializer.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared by the container and the services that get them (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_doctrine_persistence::ManagerRegistry;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result as DiResult;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_doctrine_bridge::validator::DoctrineInitializer;
use symfony_doctrine_bridge::validator::constraints::{UniqueEntity, UniqueEntityValidator};
use symfony_form::dependency_injection::services::{
    Method as FormMethod, form_type_guesser_value, form_type_value_with_methods,
};
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_validator::dependency_injection::ConstraintValidatorObject;
use symfony_validator::object_initializer_interface::ObjectInitializerInterface;

use super::object::{Method, ServiceObject};
use super::{add, required};
use crate::form::DoctrineMongoDBTypeGuesser;
use crate::form::types::DocumentType;
use crate::validator::constraints::{Unique, UniqueValidator};

/// The interfaces of `DocumentType` (through `DoctrineType`).
const DOCUMENT_TYPE_INTERFACES: &[&str] = &[
    "Symfony\\Component\\Form\\FormTypeInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// `DoctrineType::reset()` (the `kernel.reset` tag).
const DOCUMENT_TYPE_METHODS: &[FormMethod<dyn FormTypeInterface>] = &[("reset", |type_, _| {
    if let Some(document_type) = type_.as_any().downcast_ref::<DocumentType>() {
        document_type.reset();
    }
    Ok(Value::Null)
})];

/// `DoctrineInitializer::initialize($object)`.
const INITIALIZER_METHODS: &[Method<DoctrineInitializer>] = &[(
    "initialize",
    |initializer, args| {
        let Some(Value::Object(object)) = args.first() else {
            return Err(Thrown::new(
                "TypeError",
                "Symfony\\Bridge\\Doctrine\\Validator\\DoctrineInitializer::initialize(): Argument #1 ($object) must be of type object",
                0,
            ));
        };
        initializer
            .initialize(object)
            .map(|()| Value::Null)
            .map_err(|e| e.to_thrown())
    },
)];

/// The first argument, a manager registry.
pub(super) fn manager_registry(
    arguments: &PhpArray,
    class: &str,
) -> DiResult<Arc<dyn ManagerRegistry>> {
    required(
        arguments,
        class,
        0,
        "registry",
        "Doctrine\\Persistence\\ManagerRegistry",
        ManagerRegistryObject::of,
    )
}

/// Adds the constructors of the form and validator services.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    UniqueEntity::register();
    Unique::register();
    add(registry, DocumentType::CLASS, |arguments| {
        let registry = manager_registry(arguments, DocumentType::CLASS)?;
        Ok(form_type_value_with_methods(
            Arc::new(DocumentType::new(registry)),
            DOCUMENT_TYPE_INTERFACES,
            DOCUMENT_TYPE_METHODS,
        ))
    });
    add(registry, DoctrineMongoDBTypeGuesser::CLASS, |arguments| {
        let registry = manager_registry(arguments, DoctrineMongoDBTypeGuesser::CLASS)?;
        Ok(form_type_guesser_value(
            DoctrineMongoDBTypeGuesser::CLASS,
            Arc::new(DoctrineMongoDBTypeGuesser::new(registry)),
        ))
    });
    add(registry, UniqueEntityValidator::CLASS, |arguments| {
        let registry = manager_registry(arguments, UniqueEntityValidator::CLASS)?;
        Ok(ConstraintValidatorObject::value(
            UniqueEntityValidator::CLASS,
            Arc::new(UniqueValidator(UniqueEntityValidator::new(registry))),
        ))
    });
    add(registry, DoctrineInitializer::CLASS, |arguments| {
        let registry = manager_registry(arguments, DoctrineInitializer::CLASS)?;
        Ok(ServiceObject::with_methods(
            DoctrineInitializer::CLASS,
            &["Symfony\\Component\\Validator\\ObjectInitializerInterface"],
            Arc::new(DoctrineInitializer::new(registry)),
            INITIALIZER_METHODS,
        ))
    });
}
