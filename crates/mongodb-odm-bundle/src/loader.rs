//! Port of `Doctrine\Bundle\MongoDBBundle\Loader`: the loader of the
//! fixture services.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Loader/SymfonyFixturesLoader.php src/Loader/SymfonyFixturesLoaderInterface.php

#![expect(
    clippy::disallowed_types,
    reason = "fixtures are PHP objects, shared by the container, the loader and the executor"
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_data_fixtures::loader::add_fixture;
use php2rs_doctrine_data_fixtures::{AbstractLoader, FixtureInterface, Loader};

use crate::dependency_injection::compiler::fixtures_compiler_pass::FIXTURE_TAG;
use crate::fixture::{FixtureGroupInterface, ODMFixtureInterface};

/// `SymfonyFixturesLoaderInterface::class`.
pub const SYMFONY_FIXTURES_LOADER_INTERFACE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Loader\\SymfonyFixturesLoaderInterface";
/// `SymfonyFixturesLoader::class`.
pub const SYMFONY_FIXTURES_LOADER: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Loader\\SymfonyFixturesLoader";

/// A fixture with the groups of its tags.
pub type GroupedFixture = (Arc<dyn ODMFixtureInterface>, Vec<String>);

/// `interface SymfonyFixturesLoaderInterface`.
pub trait SymfonyFixturesLoaderInterface: Send + Sync {
    /// `addFixtures($fixtures)`: add multiple fixtures (`@internal`).
    ///
    /// # Errors
    ///
    /// When a fixture's dependency is not there.
    fn add_fixtures(&self, fixtures: Vec<GroupedFixture>) -> Result<(), Thrown>;

    /// `addFixture($fixture)`: add a single fixture.
    ///
    /// # Errors
    ///
    /// When the fixture's dependency is not there.
    fn add_fixture(&self, fixture: Arc<dyn ODMFixtureInterface>) -> Result<(), Thrown>;

    /// `getFixtures($groups)`: the data fixtures to execute.
    ///
    /// # Errors
    ///
    /// The errors of the loader's `getFixtures()`.
    fn get_fixtures(&self, groups: &[String]) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown>;
}

/// An entry of `$loadedFixtures`.
struct LoadedFixture {
    fixture: Arc<dyn FixtureInterface>,
    /// `$fixture::getGroups()`, of a `FixtureGroupInterface`.
    groups: Vec<String>,
}

/// `final class SymfonyFixturesLoader extends Loader implements
/// SymfonyFixturesLoaderInterface`.
#[derive(Default)]
pub struct SymfonyFixturesLoader {
    parent: Loader,
    /// The fixtures by class, in the order they were given.
    loaded_fixtures: Vec<LoadedFixture>,
    /// The classes of each group.
    groups_fixture_mapping: HashMap<String, Vec<String>>,
}

/// `(new ReflectionClass($class))->getShortName()`: a fixture without a PHP
/// name has the name of its Rust type.
fn short_name(class: &str) -> &str {
    class
        .rsplit_once('\\')
        .or_else(|| class.rsplit_once("::"))
        .map_or(class, |(_, name)| name)
}

impl SymfonyFixturesLoader {
    /// `new SymfonyFixturesLoader()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `addFixtures($fixtures)`: fixtures, each with the groups of its tags.
    ///
    /// # Errors
    ///
    /// The errors of [`AbstractLoader::add_fixture`].
    pub fn add_fixtures(&mut self, fixtures: Vec<GroupedFixture>) -> Result<(), Thrown> {
        // Because parent::addFixture may call $this->createFixture
        // we cannot call $this->addFixture in this loop
        for (fixture, groups) in fixtures {
            let class = fixture.class().to_owned();
            let own_groups = fixture
                .as_group()
                .map_or_default(FixtureGroupInterface::get_groups);
            self.set_loaded_fixture(LoadedFixture {
                fixture,
                groups: own_groups,
            });
            self.add_groups_fixture_mapping(&class, groups);
        }

        // Now that all fixtures are in the $this->loadedFixtures array,
        // it is safe to call $this->addFixture in this loop
        let fixtures: Vec<_> = self
            .loaded_fixtures
            .iter()
            .map(|loaded| Arc::clone(&loaded.fixture))
            .collect();
        for fixture in fixtures {
            self.add_fixture(fixture)?;
        }
        Ok(())
    }

    /// `addFixture($fixture)`, for a fixture that can have groups.
    ///
    /// # Errors
    ///
    /// The errors of [`AbstractLoader::add_fixture`].
    pub fn add_odm_fixture(&mut self, fixture: Arc<dyn ODMFixtureInterface>) -> Result<(), Thrown> {
        let groups = fixture
            .as_group()
            .map_or_default(FixtureGroupInterface::get_groups);
        self.set_loaded_fixture(LoadedFixture {
            fixture: fixture.clone(),
            groups,
        });
        self.add_fixture(fixture)
    }

    /// `$this->loadedFixtures[$class] = $fixture`.
    fn set_loaded_fixture(&mut self, fixture: LoadedFixture) {
        let class = fixture.fixture.class();
        match self
            .loaded_fixtures
            .iter_mut()
            .find(|loaded| loaded.fixture.class() == class)
        {
            Some(loaded) => *loaded = fixture,
            None => self.loaded_fixtures.push(fixture),
        }
    }

    fn loaded_fixture(&self, class: &str) -> Option<&LoadedFixture> {
        self.loaded_fixtures
            .iter()
            .find(|loaded| loaded.fixture.class() == class)
    }

    /// Generates an array of the groups and their fixtures.
    fn add_groups_fixture_mapping(&mut self, class_name: &str, groups: Vec<String>) {
        for group in groups {
            let classes = self.groups_fixture_mapping.entry(group).or_default();
            if !classes.iter().any(|class| class == class_name) {
                classes.push(class_name.to_owned());
            }
        }
    }

    /// `validateDependencies($fixtures, $fixture)`.
    fn validate_dependencies(
        fixtures: &[Arc<dyn FixtureInterface>],
        fixture: &dyn FixtureInterface,
    ) -> Result<(), Thrown> {
        let Some(dependent) = fixture.as_dependent() else {
            return Ok(());
        };
        dependent.get_dependencies().iter().try_for_each(|class| {
            if fixtures.iter().any(|fixture| fixture.class() == class) {
                return Ok(());
            }
            Err(Thrown::new(
                "RuntimeException",
                format!(
                    "Fixture \"{class}\" was declared as a dependency for fixture \"{}\", but it was not included in any of the loaded fixture groups.",
                    fixture.class()
                ),
                0,
            ))
        })
    }

    /// Returns the array of data fixtures to execute.
    ///
    /// # Errors
    ///
    /// The errors of [`AbstractLoader::get_fixtures`], and `RuntimeException`
    /// for a fixture whose dependency is not in the groups.
    pub fn get_fixtures_of(
        &self,
        groups: &[String],
    ) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        let mut fixtures = AbstractLoader::get_fixtures(self)?;

        if groups.is_empty() {
            return Ok(fixtures);
        }

        fixtures.retain(|fixture| {
            groups.iter().any(|group| {
                self.groups_fixture_mapping
                    .get(group)
                    .is_some_and(|classes| classes.iter().any(|class| class == fixture.class()))
            })
        });
        for fixture in &fixtures {
            Self::validate_dependencies(&fixtures, &**fixture)?;
        }
        Ok(fixtures)
    }
}

impl AbstractLoader for SymfonyFixturesLoader {
    fn loader(&self) -> &Loader {
        &self.parent
    }

    fn loader_mut(&mut self) -> &mut Loader {
        &mut self.parent
    }

    /// The groups of a fixture that [`SymfonyFixturesLoader::add_fixtures`]
    /// or [`SymfonyFixturesLoader::add_odm_fixture`] did not give are not
    /// known: a [`FixtureInterface`] has none.
    fn add_fixture(&mut self, fixture: Arc<dyn FixtureInterface>) -> Result<(), Thrown> {
        let class = fixture.class().to_owned();
        let groups = self
            .loaded_fixture(&class)
            .map_or_default(|loaded| loaded.groups.clone());
        self.set_loaded_fixture(LoadedFixture {
            fixture: Arc::clone(&fixture),
            groups: groups.clone(),
        });

        self.add_groups_fixture_mapping(&class, vec![short_name(&class).to_owned()]);
        self.add_groups_fixture_mapping(&class, groups);

        add_fixture(self, fixture)
    }

    /// Overridden to not allow new fixture classes to be instantiated.
    fn create_fixture(&self, class: &str) -> Result<Arc<dyn FixtureInterface>, Thrown> {
        // We don't actually need to create the fixture. We just return the
        // one that already exists.
        self.loaded_fixture(class)
            .map(|loaded| Arc::clone(&loaded.fixture))
            .ok_or_else(|| {
                Thrown::new(
                    "LogicException",
                    format!(
                        "The \"{class}\" fixture class is trying to be loaded, but is not available. Make sure this class is defined as a service and tagged with \"{FIXTURE_TAG}\"."
                    ),
                    0,
                )
            })
    }
}

/// The guard of the loader the container shares.
#[expect(
    clippy::disallowed_methods,
    reason = "the lock guards the lists of the loader: PHP has no locks to poison"
)]
fn lock(loader: &Mutex<SymfonyFixturesLoader>) -> MutexGuard<'_, SymfonyFixturesLoader> {
    loader.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The loader as the container shares it.
impl SymfonyFixturesLoaderInterface for Mutex<SymfonyFixturesLoader> {
    fn add_fixtures(&self, fixtures: Vec<GroupedFixture>) -> Result<(), Thrown> {
        lock(self).add_fixtures(fixtures)
    }

    fn add_fixture(&self, fixture: Arc<dyn ODMFixtureInterface>) -> Result<(), Thrown> {
        lock(self).add_odm_fixture(fixture)
    }

    fn get_fixtures(&self, groups: &[String]) -> Result<Vec<Arc<dyn FixtureInterface>>, Thrown> {
        lock(self).get_fixtures_of(groups)
    }
}
