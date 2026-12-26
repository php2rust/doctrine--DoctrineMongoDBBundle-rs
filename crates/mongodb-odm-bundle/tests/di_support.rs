//! What the `DependencyInjection` test cases share: the class registry
//! their containers see, the upstream test directory and PHPUnit's
//! `assertEquals()`.
//!
//! The classes are the recorded ones (`data/extension.json`), with the
//! Rust constructors of the run-time services (as
//! `DoctrineMongoDBBundle::build()` adopts them, so that
//! `$container->get()` builds them) and the test fixtures' classes. The
//! fixture files (`Fixtures/config`, `Fixtures/Bundles`) are read from
//! `upstream/`; the tests skip, with a note on stderr, when it is not
//! fetched.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the container's class registry is shared as an Arc"
)]

use std::path::Path;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_doctrine_mongodb_odm_bundle::attribute::AsDocumentListener;
use php2rs_doctrine_mongodb_odm_bundle::services;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::loader::{SharedContainer, lock, shared};
use symfony_dependency_injection::service_locator::register_classes;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};
use symfony_finder::fs::realpath;

use crate::extension_recorded;
pub use crate::extension_recorded::installed;

/// The namespace of the fixtures.
pub const FIXTURES: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\DependencyInjection\\Fixtures";

/// `TestAttributeListener::class`.
pub const TEST_ATTRIBUTE_LISTENER: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\DependencyInjection\\Fixtures\\Bundles\\DocumentListenerBundle\\EventListener\\TestAttributeListener";

/// `tests/DependencyInjection` of the upstream checkout, as an absolute
/// path with forward slashes; `None` when it is not fetched.
static DIR: LazyLock<Option<String>> = LazyLock::new(|| {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/doctrine/mongodb-odm-bundle/tests/DependencyInjection"
    );
    if !Path::new(dir).is_dir() {
        eprintln!("skipped: {dir} is not fetched (run scripts/fetch-upstream.sh)");
        return None;
    }
    let real = realpath(dir.as_bytes()).expect("realpath");
    Some(String::from_utf8(real).expect("UTF-8 path"))
});

/// `__DIR__` of the test cases (`tests/DependencyInjection`), if
/// `upstream/` is fetched.
pub fn dir() -> Option<&'static str> {
    DIR.as_deref()
}

/// The recorded classes, the run-time constructors and the fixtures'
/// classes.
static CLASSES: LazyLock<Arc<ClassRegistry>> = LazyLock::new(|| {
    let mut registry = (**extension_recorded::classes()).clone();
    registry.adopt_implementations(&services::run_time_classes());
    // `$container->get()` of compiled containers with service locators.
    register_classes(&mut registry);
    add_fixtures(&mut registry);
    Arc::new(registry)
});

/// The registry the tests' containers get.
pub fn classes() -> Arc<ClassRegistry> {
    installed();
    CLASSES.clone()
}

/// The fixture classes the extension and the compiler passes reflect.
fn add_fixtures(registry: &mut ClassRegistry) {
    let mut listener = ClassMetadata::class(TEST_ATTRIBUTE_LISTENER)
        .with_method(MethodMetadata::public("prePersist").with_return_type("void"))
        .with_constructor(|_| Ok(Value::Null));
    listener.attributes.push(
        AsDocumentListener {
            event: Some("prePersist".to_owned()),
            connection: Some("test".to_owned()),
            priority: Some(10),
        }
        .metadata(),
    );
    registry.add_class(listener);
    if let Some(dir) = dir() {
        for (bundle, file) in [
            ("AttributesBundle", "AttributesBundle/AttributesBundle.php"),
            (
                "DocumentListenerBundle",
                "DocumentListenerBundle/DocumentListenerBundle.php",
            ),
            ("NewXmlBundle", "NewXmlBundle/src/NewXmlBundle.php"),
            ("OtherXmlBundle", "OtherXmlBundle/OtherXmlBundle.php"),
            ("XmlBundle", "XmlBundle/XmlBundle.php"),
        ] {
            registry.add_class(
                ClassMetadata::class(&format!("{FIXTURES}\\Bundles\\{bundle}\\{bundle}"))
                    .with_parent("Symfony\\Component\\HttpKernel\\Bundle\\Bundle")
                    .with_file(&format!("{dir}/Fixtures/Bundles/{file}")),
            );
        }
    }
}

/// `new ContainerBuilder(new ParameterBag($parameters))` on the tests'
/// classes.
pub fn container(parameters: &PhpArray) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    for (name, value) in parameters.iter() {
        let name = name.to_value().to_php_string().expect("a string");
        container
            .set_parameter(&name.to_string_lossy(), value.clone())
            .expect("a parameter");
    }
    container
}

/// `getContainer($bundles)`'s `kernel.bundles` and
/// `kernel.bundles_metadata` (`Fixtures/Bundles/$bundle`, namespace
/// `Fixtures\Bundles\$bundle`).
pub fn bundles(bundles: &[&str]) -> (PhpArray, PhpArray) {
    let dir = dir().expect("upstream/");
    let mut map = PhpArray::new();
    let mut metadata_map = PhpArray::new();
    for bundle in bundles {
        let bundle_dir = format!("{dir}/Fixtures/Bundles/{bundle}");
        let bundle_namespace = format!("{FIXTURES}\\Bundles\\{bundle}");
        map.insert(
            *bundle,
            Value::from(format!("{bundle_namespace}\\{bundle}")),
        );
        metadata_map.insert(
            *bundle,
            Value::from(php2rs_compatibility_tools::value::php_array![
                "path" => bundle_dir,
                "namespace" => bundle_namespace,
            ]),
        );
    }
    (map, metadata_map)
}

/// The builder shared with itself: the lazy services, iterators and
/// service locators it creates resolve through it later.
pub fn share(container: ContainerBuilder) -> SharedContainer {
    let shared = shared(container);
    let weak = Arc::downgrade(&shared);
    lock(&shared).set_shared(weak);
    shared
}

/// `$array[$key]` (`null` when it is not set).
pub fn at(array: &PhpArray, key: impl Into<Key>) -> Value {
    array.get(&key.into()).cloned().unwrap_or(Value::Null)
}

/// A value as an array.
pub fn arr(value: &Value) -> PhpArray {
    value
        .as_array()
        .cloned()
        .unwrap_or_else(|| panic!("an array, not {value:?}"))
}

/// `new Reference($id)`.
pub fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// PHPUnit's `assertEquals($expected, $actual)`, with references and
/// definitions compared by what they hold.
pub fn equals(expected: &Value, actual: &Value) -> bool {
    match (
        Reference::from_value(expected),
        Reference::from_value(actual),
    ) {
        (Some(e), Some(a)) => return e == a,
        // A string and an object with __toString() compare as strings.
        (Some(r), None) if matches!(actual, Value::String(_)) => {
            return phpunit_equals(&Value::from(r.id()), actual);
        }
        (None, Some(r)) if matches!(expected, Value::String(_)) => {
            return phpunit_equals(expected, &Value::from(r.id()));
        }
        _ => {}
    }
    if let (Some(e), Some(a)) = (
        Definition::from_value(expected),
        Definition::from_value(actual),
    ) {
        return e.class() == a.class()
            && e.is_public() == a.is_public()
            && e.is_abstract() == a.is_abstract()
            && equals(&Value::from(e.arguments()), &Value::from(a.arguments()))
            && equals(
                &Value::from(e.method_calls()),
                &Value::from(a.method_calls()),
            )
            && equals(&Value::from(e.tags()), &Value::from(a.tags()));
    }
    match (expected, actual) {
        (Value::Array(e), Value::Array(a)) => {
            e.len() == a.len()
                && e.iter()
                    .all(|(k, v)| a.get(k).is_some_and(|w| equals(v, w)))
        }
        _ => phpunit_equals(expected, actual),
    }
}

/// `assertEquals($expected, $actual, $message)`.
#[track_caller]
pub fn assert_equals(expected: impl Into<Value>, actual: impl Into<Value>, message: &str) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        equals(&expected, &actual),
        "{message}\nexpected: {expected:?}\nactual:   {actual:?}"
    );
}

/// `assertSame($expected, $actual, $message)`.
#[track_caller]
pub fn assert_same(expected: impl Into<Value>, actual: impl Into<Value>, message: &str) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        expected.identical(&actual),
        "{message}\nexpected: {expected:?}\nactual:   {actual:?}"
    );
}

/// The method calls of a definition, as `[$method, $arguments]` pairs.
pub fn method_calls(definition: &Definition) -> Vec<PhpArray> {
    definition.method_calls().values().map(arr).collect()
}
