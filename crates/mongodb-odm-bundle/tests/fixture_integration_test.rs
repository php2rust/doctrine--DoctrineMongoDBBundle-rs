//! `FixtureIntegrationTest`, with its `IntegrationTestKernel`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/FixtureIntegrationTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares the container (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, php_array};
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::compiler::fixtures_compiler_pass::FIXTURE_TAG;
use php2rs_doctrine_mongodb_odm_bundle::services::fixtures::fixtures_loader_of;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, ContainerInterface, InvalidBehavior, Result as DiResult,
};

use crate::fixtures::{
    DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES, FOO_BUNDLE, OTHER_FIXTURES,
    REQUIRED_CONSTRUCTOR_ARGS_FIXTURES, WITH_DEPENDENCIES_FIXTURES,
};
use crate::kernels::{TestKernel, framework};

const LOADER: &str = "test.doctrine_mongodb.odm.symfony.fixtures.loader";

/// The groups of a fixture's `FIXTURE_TAG` tags; one tag without a group
/// for `&[]`.
type Fixtures = &'static [(&'static str, &'static [&'static str])];

/// The container of `new IntegrationTestKernel('dev', false)` whose
/// `addServices()` callback autowires `fixtures` and adds the public alias
/// of the loader; `None` when `upstream/` is not fetched.
fn container(fixtures: Fixtures) -> Option<Arc<dyn ContainerInterface>> {
    let add_services = move |c: &mut ContainerBuilder| -> DiResult<()> {
        for (class, groups) in fixtures {
            let definition = c.autowire(class, Some(class))?;
            if groups.is_empty() {
                definition.add_tag(FIXTURE_TAG, PhpArray::new());
            }
            for group in *groups {
                definition.add_tag(FIXTURE_TAG, php_array!["group" => *group]);
            }
        }
        c.set_alias(
            LOADER,
            Alias::new("doctrine_mongodb.odm.symfony.fixtures.loader", true),
        )?;
        Ok(())
    };
    let kernel = TestKernel::new(
        "Doctrine\\Bundle\\MongoDBBundle\\Tests\\IntegrationTestKernel",
        FOO_BUNDLE,
        move |c| {
            // build()
            c.prepend_extension_config(
                "doctrine_mongodb",
                php_array![
                    "connections" => php_array!["default" => php_array![]],
                    "document_managers" => php_array!["default" => php_array![]],
                ],
            );
            c.load_from_extension("framework", Some(framework()))?;
            add_services(c)
        },
    )?
    .create("dev");
    kernel.boot().unwrap();
    Some(kernel.get_container().unwrap())
}

/// The classes of `$loader->getFixtures($groups)`.
fn get_fixtures(
    container: &Arc<dyn ContainerInterface>,
    groups: &[&str],
) -> Result<Vec<String>, Thrown> {
    let loader = container
        .get(LOADER, InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let loader = fixtures_loader_of(&loader).expect("a SymfonyFixturesLoaderInterface");
    let groups: Vec<_> = groups.iter().map(|&group| group.to_owned()).collect();
    Ok(loader
        .get_fixtures(&groups)?
        .iter()
        .map(|fixture| fixture.class().to_owned())
        .collect())
}

#[test]
fn testFixturesLoader() {
    let Some(container) = container(&[(OTHER_FIXTURES, &[]), (WITH_DEPENDENCIES_FIXTURES, &[])])
    else {
        return;
    };

    assert_eq!(
        get_fixtures(&container, &[]).unwrap(),
        [OTHER_FIXTURES, WITH_DEPENDENCIES_FIXTURES]
    );
}

#[test]
fn testFixturesLoaderWhenFixtureHasDependencyThatIsNotYetLoaded() {
    // See https://github.com/doctrine/DoctrineFixturesBundle/issues/215
    let Some(container) = container(&[(WITH_DEPENDENCIES_FIXTURES, &[]), (OTHER_FIXTURES, &[])])
    else {
        return;
    };

    assert_eq!(
        get_fixtures(&container, &[]).unwrap(),
        [OTHER_FIXTURES, WITH_DEPENDENCIES_FIXTURES]
    );
}

#[test]
fn testExceptionIfDependentFixtureNotWired() {
    let Some(container) = container(&[(DEPENDENT_ON_REQUIRED_CONSTRUCTOR_ARGS_FIXTURES, &[])])
    else {
        return;
    };

    let error = container
        .get(LOADER, InvalidBehavior::Exception)
        .unwrap_err();
    assert_eq!(error.class(), "LogicException");
    assert!(error.message().contains(&format!("The \"{REQUIRED_CONSTRUCTOR_ARGS_FIXTURES}\" fixture class is trying to be loaded, but is not available. Make sure this class is defined as a service and tagged with \"doctrine.fixture.odm.mongodb\".")));
}

#[test]
fn testFixturesLoaderWithGroupsOptionViaInterface() {
    let Some(container) = container(&[
        // has a "staging" group via the getGroups() method
        (OTHER_FIXTURES, &[]),
        // no getGroups() method
        (WITH_DEPENDENCIES_FIXTURES, &[]),
    ]) else {
        return;
    };

    assert_eq!(
        get_fixtures(&container, &["staging"]).unwrap(),
        [OTHER_FIXTURES]
    );
}

#[test]
fn testFixturesLoaderWithGroupsOptionViaTag() {
    let Some(container) = container(&[
        // has a "staging" group via the getGroups() method
        (OTHER_FIXTURES, &["group1", "group2"]),
        // no getGroups() method
        (WITH_DEPENDENCIES_FIXTURES, &["group2"]),
    ]) else {
        return;
    };

    for (group, count) in [("staging", 1), ("group1", 1), ("group2", 2), ("group3", 0)] {
        assert_eq!(
            get_fixtures(&container, &[group]).unwrap().len(),
            count,
            "{group}"
        );
    }
}

#[test]
fn testLoadFixturesViaGroupWithMissingDependency() {
    let Some(container) = container(&[
        // has a "staging" group via the getGroups() method
        (OTHER_FIXTURES, &[]),
        // no getGroups() method
        (WITH_DEPENDENCIES_FIXTURES, &[]),
    ]) else {
        return;
    };

    let error = get_fixtures(&container, &["missingDependencyGroup"]).unwrap_err();
    assert_eq!(error.class, "RuntimeException");
    assert!(error.message.to_string_lossy().contains(&format!("Fixture \"{OTHER_FIXTURES}\" was declared as a dependency for fixture \"{WITH_DEPENDENCIES_FIXTURES}\", but it was not included in any of the loaded fixture groups.")));
}

#[test]
fn testLoadFixturesViaGroupWithFulfilledDependency() {
    let Some(container) = container(&[
        // has a "staging" group via the getGroups() method
        (OTHER_FIXTURES, &[]),
        // no getGroups() method
        (WITH_DEPENDENCIES_FIXTURES, &[]),
    ]) else {
        return;
    };

    assert_eq!(
        get_fixtures(&container, &["fulfilledDependencyGroup"]).unwrap(),
        [OTHER_FIXTURES, WITH_DEPENDENCIES_FIXTURES]
    );
}

#[test]
fn testLoadFixturesByShortName() {
    let Some(container) = container(&[
        // has a "staging" group via the getGroups() method
        (OTHER_FIXTURES, &[]),
        // no getGroups() method
        (WITH_DEPENDENCIES_FIXTURES, &[]),
    ]) else {
        return;
    };

    assert_eq!(
        get_fixtures(&container, &["OtherFixtures"]).unwrap(),
        [OTHER_FIXTURES]
    );
}
