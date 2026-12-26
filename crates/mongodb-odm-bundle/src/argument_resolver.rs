//! Port of `Doctrine\Bundle\MongoDBBundle\ArgumentResolver\DocumentValueResolver`
//! and the `MapDocument` attribute: the controller arguments that are
//! documents, resolved by the bridge's `EntityValueResolver`.
//!
//! A `MapDocument` object is the bridge's `MapEntity` (Rust has no
//! subclass), whose resolver is this one by default.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/ArgumentResolver/DocumentValueResolver.php
//! Upstream: doctrine/mongodb-odm-bundle src/Attribute/MapDocument.php

#![expect(
    clippy::disallowed_types,
    reason = "the resolver shares the entity value resolver (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_doctrine_bridge::attribute::map_entity::MapEntity;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::Throwable;

/// `MapDocument::class`.
pub const MAP_DOCUMENT: &str = "Doctrine\\Bundle\\MongoDBBundle\\Attribute\\MapDocument";

/// The parameters of `MapDocument`'s constructor, in order.
const MAP_DOCUMENT_PARAMETERS: [&str; 10] = [
    "class",
    "objectManager",
    "expr",
    "mapping",
    "exclude",
    "stripNull",
    "id",
    "disabled",
    "resolver",
    "message",
];

/// `new MapDocument(...)` with the arguments by position or name.
pub fn map_document(arguments: &PhpArray) -> Result<MapEntity, Thrown> {
    let mut named = PhpArray::new();
    named.insert("resolver", Value::from(DocumentValueResolver::CLASS));
    for (position, name) in (0..).zip(MAP_DOCUMENT_PARAMETERS) {
        if let Some(value) = arguments
            .get(&Key::Int(position))
            .or_else(|| arguments.get(&Key::from(name)))
        {
            named.insert(name, value.clone());
        }
    }
    MapEntity::from_arguments(&named)
}

/// `final class DocumentValueResolver implements ValueResolverInterface`
/// (`@internal`).
pub struct DocumentValueResolver {
    entity_value_resolver: Arc<dyn ValueResolverInterface>,
}

impl fmt::Debug for DocumentValueResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentValueResolver")
            .finish_non_exhaustive()
    }
}

impl DocumentValueResolver {
    /// `DocumentValueResolver::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\ArgumentResolver\\DocumentValueResolver";

    /// `new DocumentValueResolver($entityValueResolver)`.
    pub fn new(entity_value_resolver: Arc<dyn ValueResolverInterface>) -> Self {
        Self {
            entity_value_resolver,
        }
    }
}

impl ValueResolverInterface for DocumentValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        self.entity_value_resolver.resolve(request, argument)
    }
}
