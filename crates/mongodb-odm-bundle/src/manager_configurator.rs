//! Port of `Doctrine\Bundle\MongoDBBundle\ManagerConfigurator`: the
//! configurator of a document manager.
//!
//! `loadTypes()` gets class names; the Rust type of a class is one the ODM
//! already registers, or one the application gives with
//! [`register_type_class`]. In the same way, the configuration names the
//! class of a filter, which the application gives with
//! [`register_filter_class`].
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/ManagerConfigurator.php

#![expect(
    clippy::disallowed_types,
    reason = "the ODM shares its mapping types and its filters (Arc)"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_doctrine_mongodb_odm::DocumentManager;
use php2rs_doctrine_mongodb_odm::query::{BsonFilter, FilterClass};
use php2rs_doctrine_mongodb_odm::types::{self, TypeRef};

/// The types [`register_type_class`] got.
static TYPE_CLASSES: Mutex<Vec<TypeRef>> = Mutex::new(Vec::new());

/// `new $className($dm)` of a filter class.
pub type FilterConstructor =
    Arc<dyn Fn(&Arc<DocumentManager>) -> Arc<dyn BsonFilter> + Send + Sync>;

/// The filter classes [`register_filter_class`] got.
static FILTER_CLASSES: Mutex<Vec<(String, FilterConstructor)>> = Mutex::new(Vec::new());

#[expect(
    clippy::disallowed_methods,
    reason = "a panic in another thread leaves the data usable, as PHP has no poisoning"
)]
fn lock<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes `create` the constructor of the filter class `class`, for the
/// `filters` of the configuration (PHP's autoloader finds the class).
pub fn register_filter_class(class: &str, create: FilterConstructor) {
    let class = class.trim_start_matches('\\');
    let mut classes = lock(&FILTER_CLASSES);
    classes.retain(|(known, _)| !known.eq_ignore_ascii_case(class));
    classes.push((class.to_owned(), create));
}

/// The filter of the class, with its parameters.
///
/// # Errors
///
/// `Error` for a class that no one registered.
pub fn filter_class(class: &str, parameters: PhpArray) -> Result<FilterClass, Thrown> {
    let name = class.trim_start_matches('\\');
    lock(&FILTER_CLASSES)
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map(|(known, create)| FilterClass {
            class_name: known.clone(),
            create: Arc::clone(create),
            parameters,
        })
        .ok_or_else(|| Thrown::new("Error", format!("Class \"{name}\" not found"), 0))
}

/// Makes `type_object` the type of its class, for the `types` of the
/// configuration (PHP's autoloader finds the class).
pub fn register_type_class(type_object: TypeRef) {
    let mut classes = lock(&TYPE_CLASSES);
    classes.retain(|known| !known.class().eq_ignore_ascii_case(type_object.class()));
    classes.push(type_object);
}

/// `new $class()`: the type of the class.
fn type_of_class(class: &str) -> Result<TypeRef, Thrown> {
    let class = class.trim_start_matches('\\');
    let registered = lock(&TYPE_CLASSES)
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
    fn enable_filters(&self, document_manager: &DocumentManager) -> Result<(), Thrown> {
        if self.enabled_filters.is_empty() {
            return Ok(());
        }

        let filter_collection = document_manager.get_filter_collection();
        for filter in &self.enabled_filters {
            filter_collection.enable(filter)?;
        }
        Ok(())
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
