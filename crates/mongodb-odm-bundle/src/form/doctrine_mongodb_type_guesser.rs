//! Port of `Doctrine\Bundle\MongoDBBundle\Form\DoctrineMongoDBTypeGuesser`:
//! tries to guess form types according to ODM mappings.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Form/DoctrineMongoDBTypeGuesser.php

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_mongodb_odm::mapping::class_metadata::ClassMetadata;
use php2rs_doctrine_mongodb_odm::types;
use php2rs_doctrine_persistence::ManagerRegistry;
use php2rs_doctrine_persistence::mapping::ClassMetadata as _;
use symfony_form::exception::Error;
use symfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use symfony_form::guess::{HIGH_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess};

use super::types::DocumentType;

const CORE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\";

/// The metadata of a class with the name of its manager.
type Cached = Option<(Arc<ClassMetadata>, String)>;

/// `class DoctrineMongoDBTypeGuesser implements FormTypeGuesserInterface`.
pub struct DoctrineMongoDBTypeGuesser {
    registry: Arc<dyn ManagerRegistry>,
    cache: Mutex<HashMap<String, Cached>>,
}

impl fmt::Debug for DoctrineMongoDBTypeGuesser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DoctrineMongoDBTypeGuesser")
            .finish_non_exhaustive()
    }
}

/// `$e instanceof Doctrine\Persistence\Mapping\MappingException`.
fn is_mapping_exception(e: &Thrown) -> bool {
    [
        "Doctrine\\ODM\\MongoDB\\Mapping\\MappingException",
        "Doctrine\\Persistence\\Mapping\\MappingException",
    ]
    .contains(&e.class.as_str())
}

/// `new TypeGuess($type, $options, $confidence)`.
fn type_guess(
    r#type: &str,
    options: PhpArray,
    confidence: i64,
) -> Result<Option<Arc<TypeGuess>>, Error> {
    Ok(Some(Arc::new(TypeGuess::new(r#type, options, confidence)?)))
}

/// `new ValueGuess($value, $confidence)`.
fn value_guess(value: Value, confidence: i64) -> Result<Option<Arc<ValueGuess>>, Error> {
    Ok(Some(Arc::new(ValueGuess::new(value, confidence)?)))
}

/// `$mapping['type']`.
fn type_of(mapping: &PhpArray) -> Option<&str> {
    mapping
        .get(&Key::from("type"))
        .and_then(Value::as_string)
        .and_then(PhpString::to_str)
}

impl DoctrineMongoDBTypeGuesser {
    /// `DoctrineMongoDBTypeGuesser::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Form\\DoctrineMongoDBTypeGuesser";

    /// `new DoctrineMongoDBTypeGuesser($registry)`.
    pub fn new(registry: Arc<dyn ManagerRegistry>) -> Self {
        Self {
            registry,
            cache: Mutex::default(),
        }
    }

    /// `getMetadata($class)`.
    ///
    /// # Errors
    ///
    /// What the registry throws, and errors other than mapping exceptions.
    #[expect(
        clippy::disallowed_methods,
        reason = "a panic in another thread leaves the cache usable, as PHP has no poisoning"
    )]
    pub fn get_metadata(&self, class: &str) -> Result<Cached, Error> {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cached) = cache.get(class) {
            return Ok(cached.clone());
        }

        let mut found = None;
        for (name, dm) in self.registry.get_managers().map_err(Error::php)? {
            let Some(dm) = document_manager_of(dm) else {
                continue;
            };
            match dm.get_class_metadata(class) {
                Ok(metadata) => {
                    found = Some((metadata, name));
                    break;
                }
                // not an entity or mapped super class
                Err(e) if is_mapping_exception(&e) => {}
                Err(e) => return Err(Error::php(e)),
            }
        }
        cache.insert(class.to_owned(), found.clone());
        drop(cache);
        Ok(found)
    }

    /// The metadata of the class, if it has the field.
    fn metadata_with_field(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ClassMetadata>>, Error> {
        Ok(self
            .get_metadata(class)?
            .map(|(metadata, _)| metadata)
            .filter(|metadata| metadata.has_field(property)))
    }
}

impl FormTypeGuesserInterface for DoctrineMongoDBTypeGuesser {
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        let Some(metadata) = self.metadata_with_field(class, property)? else {
            return Ok(None);
        };

        let mapping = metadata.get_field_mapping(property).map_err(Error::php)?;
        if metadata.has_association(property) {
            let multiple = metadata.is_collection_valued_association(property);

            return type_guess(
                DocumentType::CLASS,
                php_array![
                    "class" => mapping
                        .get(&Key::from("targetDocument"))
                        .cloned()
                        .unwrap_or_default(),
                    "multiple" => multiple,
                    "expanded" => multiple
                ],
                HIGH_CONFIDENCE,
            );
        }

        let (short, confidence) = match type_of(&mapping) {
            Some(types::COLLECTION) => ("CollectionType", MEDIUM_CONFIDENCE),
            Some(types::BOOL | types::BOOLEAN) => ("CheckboxType", HIGH_CONFIDENCE),
            Some(types::DATE | types::TIMESTAMP) => ("DateTimeType", HIGH_CONFIDENCE),
            Some(types::FLOAT) => ("NumberType", MEDIUM_CONFIDENCE),
            Some(types::INT | types::INTEGER) => ("IntegerType", MEDIUM_CONFIDENCE),
            Some(types::STRING) => ("TextType", MEDIUM_CONFIDENCE),
            _ => return Ok(None),
        };
        type_guess(&format!("{CORE}{short}"), PhpArray::new(), confidence)
    }

    fn guess_required(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        let Some(metadata) = self.metadata_with_field(class, property)? else {
            return Ok(None);
        };

        if !metadata.read().is_nullable(property).map_err(Error::php)? {
            return value_guess(Value::Bool(true), HIGH_CONFIDENCE);
        }

        value_guess(Value::Bool(false), MEDIUM_CONFIDENCE)
    }

    fn guess_max_length(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(None)
    }

    fn guess_pattern(&self, class: &str, property: &str) -> Result<Option<Arc<ValueGuess>>, Error> {
        let Some(metadata) = self.metadata_with_field(class, property)? else {
            return Ok(None);
        };
        if metadata.has_association(property) {
            return Ok(None);
        }

        let mapping = metadata.get_field_mapping(property).map_err(Error::php)?;

        if type_of(&mapping) == Some(types::FLOAT) {
            return value_guess(Value::Null, MEDIUM_CONFIDENCE);
        }

        Ok(None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
