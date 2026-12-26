//! Port of `Doctrine\Bundle\MongoDBBundle\Fixture`: the interfaces of
//! fixture services, and `Fixture`.
//!
//! PHP asks a fixture `instanceof FixtureGroupInterface`; here a fixture
//! answers with [`ODMFixtureInterface::as_group`].
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Fixture/Fixture.php src/Fixture/FixtureGroupInterface.php src/Fixture/ODMFixtureInterface.php

use php2rs_doctrine_data_fixtures::{AbstractFixture, FixtureInterface};

/// `Fixture::class`.
pub const FIXTURE: &str = "Doctrine\\Bundle\\MongoDBBundle\\Fixture\\Fixture";
/// `ODMFixtureInterface::class`.
pub const ODM_FIXTURE_INTERFACE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Fixture\\ODMFixtureInterface";
/// `FixtureGroupInterface::class`.
pub const FIXTURE_GROUP_INTERFACE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Fixture\\FixtureGroupInterface";

/// `abstract class Fixture`: base class designed for data fixtures so they
/// don't have to extend and implement different classes/interfaces
/// according to their needs.
///
/// A fixture keeps one as a field, as it does an [`AbstractFixture`].
pub type Fixture = AbstractFixture;

/// `ODMFixtureInterface`: marks your fixtures that are specifically for the
/// ODM.
pub trait ODMFixtureInterface: FixtureInterface {
    /// `$fixture instanceof FixtureGroupInterface`.
    fn as_group(&self) -> Option<&dyn FixtureGroupInterface> {
        None
    }
}

/// `FixtureGroupInterface`: should be implemented by classes that have
/// fixtures that are in one or more fixture groups.
pub trait FixtureGroupInterface {
    /// This method must return an array of groups on which the implementing
    /// class belongs to (a static method in PHP).
    fn get_groups(&self) -> Vec<String>;
}
