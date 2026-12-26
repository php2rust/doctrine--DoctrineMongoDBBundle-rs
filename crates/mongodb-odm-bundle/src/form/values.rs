//! The ODM's query builder as a PHP object, for the form options: a
//! `query_builder` closure gets the repository (a
//! [`RepositoryObject`](crate::repository::RepositoryObject)) and gives a
//! builder.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_doctrine_mongodb_odm::query::Builder;

/// `Doctrine\ODM\MongoDB\Query\Builder::class`.
pub const QUERY_BUILDER: &str = "Doctrine\\ODM\\MongoDB\\Query\\Builder";

/// A `Doctrine\ODM\MongoDB\Query\Builder` as a PHP object.
#[derive(Debug)]
pub struct QueryBuilderObject(Builder);

impl QueryBuilderObject {
    /// The builder as a value.
    #[must_use]
    pub fn value(builder: Builder) -> Value {
        Value::new_object(Self(builder))
    }

    /// `$value instanceof Builder ? clone $value : null`.
    #[must_use]
    pub fn builder_of(value: &Value) -> Option<Builder> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| object.0.clone())
    }
}

impl PhpObject for QueryBuilderObject {
    fn class(&self) -> &str {
        QUERY_BUILDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}
