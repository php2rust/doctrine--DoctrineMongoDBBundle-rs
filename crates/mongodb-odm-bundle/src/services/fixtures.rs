//! The fixtures loader service, and the fixture services.
//!
//! PHP's container creates a class by its name. Here the class registry of
//! the container holds a constructor for each class: [`register_fixture`]
//! declares a fixture of the application.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a service is shared by the container and the services that get it (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_doctrine_data_fixtures::loader::{FIXTURE_INTERFACE, SHARED_FIXTURE_INTERFACE};
use php2rs_doctrine_persistence::php_reflection::{self, ClassInfo};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Result as DiResult;

use super::{ServiceObject, string};
use crate::fixture::{
    FIXTURE, FIXTURE_GROUP_INTERFACE, ODM_FIXTURE_INTERFACE, ODMFixtureInterface,
};
use crate::loader::{
    SYMFONY_FIXTURES_LOADER, SYMFONY_FIXTURES_LOADER_INTERFACE, SymfonyFixturesLoader,
    SymfonyFixturesLoaderInterface,
};

/// `Doctrine\Common\DataFixtures\Loader`.
const LOADER: &str = "Doctrine\\Common\\DataFixtures\\Loader";

/// `Doctrine\Common\DataFixtures\AbstractFixture`.
const ABSTRACT_FIXTURE: &str = "Doctrine\\Common\\DataFixtures\\AbstractFixture";

/// A fixture as the service of its class.
#[must_use]
pub fn fixture_value(fixture: Arc<dyn ODMFixtureInterface>) -> Value {
    let class = fixture.class().to_owned();
    ServiceObject::value(class, &[ODM_FIXTURE_INTERFACE, FIXTURE_INTERFACE], fixture)
}

/// The fixtures loader that `value` is.
#[must_use]
pub fn fixtures_loader_of(value: &Value) -> Option<Arc<dyn SymfonyFixturesLoaderInterface>> {
    ServiceObject::<Mutex<SymfonyFixturesLoader>>::of(value)
        .map(|loader| loader as _)
        .or_else(|| ServiceObject::<dyn SymfonyFixturesLoaderInterface>::of(value))
}

/// Declares the fixture class of `metadata`, which `new` makes from the
/// constructor's arguments, in the container's class registry and in the
/// class table the loader looks for dependencies in.
pub fn register_fixture(
    registry: &mut ClassRegistry,
    metadata: ClassMetadata,
    new: impl Fn(&PhpArray) -> DiResult<Arc<dyn ODMFixtureInterface>> + Send + Sync + 'static,
) {
    let class = ClassInfo::class(&metadata.name).implements(FIXTURE_INTERFACE);
    php_reflection::register_class(class);
    registry.add_implementation(
        metadata.with_constructor(move |arguments| new(arguments).map(fixture_value)),
    );
}

fn type_error(method: &str, name: &str, type_name: &str, given: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{SYMFONY_FIXTURES_LOADER}::{method}(): Argument #1 (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// `SymfonyFixturesLoader::addFixtures($fixtures)`, on PHP values.
fn add_fixtures(
    loader: &Mutex<SymfonyFixturesLoader>,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let entries = arguments.first().cloned().unwrap_or_default();
    let entries = entries
        .as_array()
        .ok_or_else(|| type_error("addFixtures", "fixtures", "array", &entries))?;
    let mut fixtures = Vec::new();
    for entry in entries.values().filter_map(Value::as_array) {
        let fixture = entry
            .get(&Key::from("fixture"))
            .cloned()
            .unwrap_or_default();
        let fixture = ServiceObject::<dyn ODMFixtureInterface>::of(&fixture)
            .ok_or_else(|| type_error("addFixture", "fixture", FIXTURE_INTERFACE, &fixture))?;
        let groups = entry
            .get(&Key::from("groups"))
            .and_then(Value::as_array)
            .map_or_default(|groups| groups.values().map(string).collect());
        fixtures.push((fixture, groups));
    }
    SymfonyFixturesLoaderInterface::add_fixtures(loader, fixtures)?;
    Ok(Value::Null)
}

/// Declares the classes of the fixtures and the loader.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        SYMFONY_FIXTURES_LOADER_INTERFACE,
        FIXTURE_INTERFACE,
        FIXTURE_GROUP_INTERFACE,
        "Doctrine\\Common\\DataFixtures\\DependentFixtureInterface",
        "Doctrine\\Common\\DataFixtures\\OrderedFixtureInterface",
    ] {
        registry.add_implementation(ClassMetadata::interface(interface));
    }
    for interface in [ODM_FIXTURE_INTERFACE, SHARED_FIXTURE_INTERFACE] {
        registry.add_implementation(
            ClassMetadata::interface(interface).with_interfaces(&[FIXTURE_INTERFACE]),
        );
    }
    // A class whose ancestor is unknown cannot be reflected.
    for parent in [
        ClassMetadata::class(LOADER),
        ClassMetadata::class(ABSTRACT_FIXTURE)
            .with_abstract(true)
            .with_interfaces(&[SHARED_FIXTURE_INTERFACE]),
        ClassMetadata::class(FIXTURE)
            .with_abstract(true)
            .with_parent(ABSTRACT_FIXTURE)
            .with_interfaces(&[ODM_FIXTURE_INTERFACE]),
    ] {
        registry.add_implementation(parent);
    }
    registry.add_implementation(
        ClassMetadata::class(SYMFONY_FIXTURES_LOADER)
            .with_parent(LOADER)
            .with_interfaces(&[SYMFONY_FIXTURES_LOADER_INTERFACE])
            .with_constructor(|_| {
                Ok(ServiceObject::with_methods(
                    SYMFONY_FIXTURES_LOADER,
                    &[LOADER, SYMFONY_FIXTURES_LOADER_INTERFACE],
                    Arc::new(Mutex::new(SymfonyFixturesLoader::new())),
                    &[("addFixtures", add_fixtures)],
                ))
            }),
    );
}
