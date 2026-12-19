//! Port of `Doctrine\Bundle\MongoDBBundle\ManagerConfigurator`: the
//! configurator of a document manager.
//!
//! Enabling filters is an error: the ODM port has no filter collection.
//!
//! `loadTypes()` gets class names; the Rust type of a class is one the ODM
//! already registers, or one the application gives with
//! [`register_type_class`].
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/ManagerConfigurator.php

#![expect(
    clippy::disallowed_types,
    reason = "the ODM shares its mapping types (Arc)"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, Thrown, Value};
use php2rust_doctrine_mongodb_odm::DocumentManager;
use php2rust_doctrine_mongodb_odm::types::{self, TypeRef};

/// The types [`register_type_class`] got.
static TYPE_CLASSES: Mutex<Vec<TypeRef>> = Mutex::new(Vec::new());

#[expect(
    clippy::disallowed_methods,
    reason = "a panic in another thread leaves the data usable, as PHP has no poisoning"
)]
fn type_classes() -> MutexGuard<'static, Vec<TypeRef>> {
    TYPE_CLASSES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes `type_object` the type of its class, for the `types` of the
/// configuration (PHP's autoloader finds the class).
pub fn register_type_class(type_object: TypeRef) {
    let mut classes = type_classes();
    classes.retain(|known| !known.class().eq_ignore_ascii_case(type_object.class()));
    classes.push(type_object);
}

/// `new $class()`: the type of the class.
fn type_of_class(class: &str) -> Result<TypeRef, Thrown> {
    let class = class.trim_start_matches('\\');
    let registered = type_classes()
        .iter()
        .find(|known| known.class().eq_ignore_ascii_case(class))
        .map(Arc::clone);
    if let Some(registered) = registered {
        return Ok(registered);
    }
    for (name, known) in types::get_types_map() {
        if known.eq_ignore_ascii_case(class) {
            return types::get_type(&name);
        }
    }
    Err(Thrown::new(
        "Error",
        format!("Class \"{class}\" not found"),
        0,
    ))
}

/// The string of a value (`(string)`), lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `class ManagerConfigurator`.
#[derive(Debug, Clone, Default)]
pub struct ManagerConfigurator {
    enabled_filters: Vec<String>,
}

impl ManagerConfigurator {
    /// `ManagerConfigurator::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\ManagerConfigurator";

    /// `new ManagerConfigurator($enabledFilters)`.
    #[must_use]
    pub const fn new(enabled_filters: Vec<String>) -> Self {
        Self { enabled_filters }
    }

    /// `configure($documentManager)`.
    pub fn configure(&self, document_manager: &DocumentManager) -> Result<(), Thrown> {
        self.enable_filters(document_manager)
    }

    /// `enableFilters($documentManager)`: enables filters for a given
    /// document manager.
    fn enable_filters(&self, _document_manager: &DocumentManager) -> Result<(), Thrown> {
        self.enabled_filters.first().map_or(Ok(()), |filter| {
            Err(Thrown::new(
                "LogicException",
                format!(
                    "The filter \"{filter}\" cannot be enabled: the ODM's filters are not ported."
                ),
                0,
            ))
        })
    }

    /// `loadTypes($types)`: loads custom types.
    pub fn load_types(types: &PhpArray) -> Result<(), Thrown> {
        for (name, config) in types.iter() {
            let name = string(&name.to_value());
            let class = config
                .as_array()
                .and_then(|config| config.get(&Key::from("class")))
                .map_or_default(string);
            let type_object = type_of_class(&class)?;
            if types::has_type(&name) {
                types::override_type(&name, type_object)?;
            } else {
                types::add_type(&name, type_object)?;
            }
        }
        Ok(())
    }
}
