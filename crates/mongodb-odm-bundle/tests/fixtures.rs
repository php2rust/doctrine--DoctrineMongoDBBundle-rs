//! The bundles of upstream's `tests/Fixtures`: `FooBundle` and
//! `CommandBundle`, their fixture classes and `CommandBundle`'s document.
//! (`FooBundle`'s document is in `test_kernel`.)
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/FooBundle/FooBundle.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/FooBundle/DataFixtures/DependentOnRequiredConstructorArgsFixtures.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/FooBundle/DataFixtures/OtherFixtures.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/FooBundle/DataFixtures/RequiredConstructorArgsFixtures.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/FooBundle/DataFixtures/WithDependenciesFixtures.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/CommandBundle/CommandBundle.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/CommandBundle/DataFixtures/OtherFixtures.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/CommandBundle/DataFixtures/UserFixtures.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/CommandBundle/Document/User.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares the fixtures and the bundles (Arc)"
)]

use std::pin::Pin;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_data_fixtures::{DependentFixtureInterface, FixtureInterface};
use php2rs_doctrine_mongodb_odm::mapping::attributes::{
    ClassAttributes, Document, Id, register_attributes,
};
use php2rs_doctrine_mongodb_odm::object::declare_class;
use php2rs_doctrine_mongodb_odm_bundle::fixture::{
    FIXTURE_GROUP_INTERFACE, FixtureGroupInterface, ODM_FIXTURE_INTERFACE, ODMFixtureInterface,
};
use php2rs_doctrine_mongodb_odm_bundle::services::fixtures::register_fixture;
use php2rs_doctrine_persistence::ObjectManager;
use php2rs_doctrine_persistence::php_reflection::{ClassInfo, PropertyInfo};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

const DEPENDENT_FIXTURE_INTERFACE: &str =
    "Doctrine\\Common\\DataFixtures\\DependentFixtureInterface";

/// `FooBundle::class`.
pub const FOO_BUNDLE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\FooBundle";
/// `CommandBundle::class`.
pub const COMMAND_BUNDLE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\CommandBundle\\CommandBundle";
/// `CommandBundle\Document\User::class`.
pub const COMMAND_USER: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\CommandBundle\\Document\\User";

/// `FooBundle\DataFixtures\DependentOnRequiredConstructorArgsFixtures::class`.
pub const DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\DependentOnRequiredConstructorArgsFixtures";
/// `FooBundle\DataFixtures\OtherFixtures::class`.
pub const OTHER_FIXTURES: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\OtherFixtures";
/// `FooBundle\DataFixtures\RequiredConstructorArgsFixtures::class`.
pub const REQUIRED_CONSTRUCTOR_ARGS_FIXTURES: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\RequiredConstructorArgsFixtures";
/// `FooBundle\DataFixtures\WithDependenciesFixtures::class`.
pub const WITH_DEPENDENCIES_FIXTURES: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\DataFixtures\\WithDependenciesFixtures";
/// `CommandBundle\DataFixtures\UserFixtures::class`.
pub const COMMAND_USER_FIXTURES: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\CommandBundle\\DataFixtures\\UserFixtures";
/// `CommandBundle\DataFixtures\OtherFixtures::class`.
pub const COMMAND_OTHER_FIXTURES: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\CommandBundle\\DataFixtures\\OtherFixtures";

/// `class FooBundle extends Bundle` (or `CommandBundle`): its file.
struct TestBundle(String);

impl BundleSubclass for TestBundle {
    fn file_name(&self) -> String {
        self.0.clone()
    }
}

/// `$dir/tests/Fixtures/$name/$name.php` of the bundle `class`.
fn bundle_file(upstream: &str, class: &str) -> String {
    let name = class.rsplit('\\').next().unwrap();
    format!("{upstream}/tests/Fixtures/{name}/{name}.php")
}

/// `new $class()` of [`FOO_BUNDLE`] or [`COMMAND_BUNDLE`].
pub fn bundle(upstream: &str, class: &'static str) -> Arc<dyn BundleInterface> {
    Arc::new(Bundle::new(class, TestBundle(bundle_file(upstream, class))))
}

/// Declares `CommandBundle\Document\User`.
pub fn declare_command_user(upstream: &str) {
    declare_class(
        ClassInfo::class(COMMAND_USER)
            .file(format!(
                "{upstream}/tests/Fixtures/CommandBundle/Document/User.php"
            ))
            .property(
                PropertyInfo::typed("id", "string", true)
                    .private()
                    .default_value(Value::Null),
            ),
    );
    register_attributes(
        ClassAttributes::new(COMMAND_USER)
            .class(Document::default())
            .property("id", [Id::default().into()]),
    );
}

/// A fixture class whose `load()` does nothing.
struct Fixture {
    class: &'static str,
    /// `getDependencies()`, of a `DependentFixtureInterface`.
    dependencies: Option<&'static [&'static str]>,
    /// `getGroups()`, of a `FixtureGroupInterface`.
    groups: Option<&'static [&'static str]>,
}

impl FixtureInterface for Fixture {
    fn class(&self) -> &str {
        self.class
    }

    fn load<'a>(
        &'a self,
        _manager: &'a Arc<dyn ObjectManager>,
    ) -> Pin<Box<dyn Future<Output = Result<(), Thrown>> + Send + 'a>> {
        Box::pin(async { Ok(()) })
    }

    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        self.dependencies.is_some().then_some(self as _)
    }
}

impl DependentFixtureInterface for Fixture {
    fn get_dependencies(&self) -> Vec<String> {
        strings(self.dependencies)
    }
}

impl ODMFixtureInterface for Fixture {
    fn as_group(&self) -> Option<&dyn FixtureGroupInterface> {
        self.groups.is_some().then_some(self as _)
    }
}

impl FixtureGroupInterface for Fixture {
    fn get_groups(&self) -> Vec<String> {
        strings(self.groups)
    }
}

fn strings(list: Option<&[&str]>) -> Vec<String> {
    list.unwrap_or_default()
        .iter()
        .map(|&s| s.to_owned())
        .collect()
}

fn register(
    registry: &mut ClassRegistry,
    class: &'static str,
    dependencies: Option<&'static [&'static str]>,
    groups: Option<&'static [&'static str]>,
) {
    let mut interfaces = vec![ODM_FIXTURE_INTERFACE];
    if dependencies.is_some() {
        interfaces.push(DEPENDENT_FIXTURE_INTERFACE);
    }
    if groups.is_some() {
        interfaces.push(FIXTURE_GROUP_INTERFACE);
    }
    let metadata = ClassMetadata::class(class).with_interfaces(&interfaces);
    register_fixture(registry, metadata, move |_| {
        Ok(Arc::new(Fixture {
            class,
            dependencies,
            groups,
        }))
    });
}

/// Declares the bundles and the fixture classes, as PHP's autoloader finds
/// them.
pub fn register_classes(registry: &mut ClassRegistry, upstream: &str) {
    for class in [FOO_BUNDLE, COMMAND_BUNDLE] {
        registry.add_class(
            ClassMetadata::class(class)
                .with_parent("Symfony\\Component\\HttpKernel\\Bundle\\Bundle")
                .with_file(&bundle_file(upstream, class)),
        );
    }

    register(
        registry,
        OTHER_FIXTURES,
        None,
        Some(&["staging", "fulfilledDependencyGroup"]),
    );
    register(
        registry,
        WITH_DEPENDENCIES_FIXTURES,
        Some(&[OTHER_FIXTURES]),
        Some(&["missingDependencyGroup", "fulfilledDependencyGroup"]),
    );
    register(
        registry,
        DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES,
        Some(&[REQUIRED_CONSTRUCTOR_ARGS_FIXTURES]),
        None,
    );
    let metadata = ClassMetadata::class(REQUIRED_CONSTRUCTOR_ARGS_FIXTURES)
        .with_interfaces(&[ODM_FIXTURE_INTERFACE])
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![
            ParameterMetadata::new("fooRequiredArg", Some("mixed")),
        ]));
    register_fixture(registry, metadata, |_| {
        Ok(Arc::new(Fixture {
            class: REQUIRED_CONSTRUCTOR_ARGS_FIXTURES,
            dependencies: None,
            groups: None,
        }))
    });

    register(registry, COMMAND_USER_FIXTURES, None, Some(&["test_group"]));
    register(registry, COMMAND_OTHER_FIXTURES, None, None);
}
