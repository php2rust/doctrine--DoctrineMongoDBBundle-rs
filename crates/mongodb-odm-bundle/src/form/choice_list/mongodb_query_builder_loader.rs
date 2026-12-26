//! Port of `Doctrine\Bundle\MongoDBBundle\Form\ChoiceList\MongoDBQueryBuilderLoader`:
//! gets documents through the MongoDB query builder.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Form/ChoiceList/MongoDBQueryBuilderLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_doctrine_mongodb_odm::query::{Builder, QueryResult};
use php2rs_doctrine_persistence::ObjectManager;
use symfony_doctrine_bridge::form::choice_list::EntityLoaderInterface;
use symfony_form::callable::Callable;
use symfony_form::exception::Error;

use crate::form::types::DocumentTypeLoader;
use crate::form::values::{QUERY_BUILDER, QueryBuilderObject};

/// `class MongoDBQueryBuilderLoader implements EntityLoaderInterface`.
#[derive(Debug, Clone)]
pub struct MongoDBQueryBuilderLoader {
    query_builder: Builder,
}

/// `array_values($builder->getQuery()->execute()->toArray())`.
fn documents(builder: &Builder) -> Result<PhpArray, Thrown> {
    let documents = match builder.get_query()?.execute()? {
        QueryResult::Iterator(mut iterator) => iterator.to_array()?,
        other => {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Call to a member function toArray() on {}",
                    other.into_value().debug_type()
                ),
                0,
            ));
        }
    };
    Ok(PhpArray::list(documents.values().cloned()))
}

impl MongoDBQueryBuilderLoader {
    /// `MongoDBQueryBuilderLoader::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Form\\ChoiceList\\MongoDBQueryBuilderLoader";

    /// `new MongoDBQueryBuilderLoader($queryBuilder)`.
    #[must_use]
    pub const fn new(query_builder: Builder) -> Self {
        Self { query_builder }
    }

    /// `new MongoDBQueryBuilderLoader($queryBuilder, $manager, $class)`: a
    /// builder, or a closure that gets the repository and gives one.
    ///
    /// # Errors
    ///
    /// `UnexpectedTypeException` when it gives something else.
    pub fn from_value(
        query_builder: &Value,
        manager: &Arc<dyn ObjectManager>,
        class: &str,
    ) -> Result<Self, Error> {
        let query_builder = match Callable::from_value(query_builder) {
            Some(closure) => closure.call(&[DocumentTypeLoader::repository(manager, class)?])?,
            None => query_builder.clone(),
        };
        QueryBuilderObject::builder_of(&query_builder)
            .map(Self::new)
            .ok_or_else(|| Error::unexpected_type(&query_builder, QUERY_BUILDER))
    }
}

impl EntityLoaderInterface for MongoDBQueryBuilderLoader {
    fn get_entities(&self) -> Result<PhpArray, Error> {
        documents(&self.query_builder).map_err(Error::php)
    }

    fn get_entities_by_ids(&self, identifier: &str, values: &PhpArray) -> Result<PhpArray, Error> {
        let mut qb = self.query_builder.clone();
        qb.field(identifier).r#in(values);

        documents(&qb).map_err(Error::php)
    }
}
