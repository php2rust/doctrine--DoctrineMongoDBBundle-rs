//! Port of `Doctrine\Bundle\MongoDBBundle\Attribute\AsDocumentListener`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Attribute/AsDocumentListener.php

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_dependency_injection::class_metadata::AttributeMetadata;

/// `#[AsDocumentListener]`: service tag to autoconfigure document
/// listeners. [`AsDocumentListener::metadata`] puts it on a class of the
/// container's class registry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsDocumentListener {
    /// The event the service listens to.
    pub event: Option<String>,
    /// The connection whose event manager gets the listener; all without.
    pub connection: Option<String>,
    /// The priority of the listener.
    pub priority: Option<i64>,
}

impl AsDocumentListener {
    /// `AsDocumentListener::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Attribute\\AsDocumentListener";

    /// `#[AsDocumentListener($event)]`.
    pub fn new(event: &str) -> Self {
        Self {
            event: Some(event.to_owned()),
            ..Self::default()
        }
    }

    /// The attribute, as a class declares it.
    pub fn metadata(&self) -> AttributeMetadata {
        let string = |value: &Option<String>| value.as_deref().map_or(Value::Null, Value::from);
        AttributeMetadata {
            class: Self::CLASS.to_owned(),
            arguments: php_array![
                "event" => string(&self.event),
                "connection" => string(&self.connection),
                "priority" => self.priority.map_or(Value::Null, Value::Int),
            ],
        }
    }
}
