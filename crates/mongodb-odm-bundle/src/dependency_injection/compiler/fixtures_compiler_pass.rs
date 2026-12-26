//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\Compiler\FixturesCompilerPass:
//! gives the fixtures loader the fixture services with their groups.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DependencyInjection/Compiler/FixturesCompilerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `FixturesCompilerPass::FIXTURE_TAG`.
pub const FIXTURE_TAG: &str = "doctrine.fixture.odm.mongodb";

const LOADER: &str = "doctrine_mongodb.odm.symfony.fixtures.loader";

/// `final class FixturesCompilerPass implements CompilerPassInterface`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct FixturesCompilerPass;

impl FixturesCompilerPass {
    /// The class name.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\DependencyInjection\\Compiler\\FixturesCompilerPass";
}

impl CompilerPassInterface for FixturesCompilerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition(LOADER) {
            return Ok(());
        }

        let definition = container.get_definition(LOADER)?;

        let mut fixtures = PhpArray::new();
        for (id, tags) in container
            .find_tagged_service_ids(FIXTURE_TAG, false)?
            .iter()
        {
            let groups = tags
                .values()
                .filter_map(|tag| tag.as_array()?.get(&Key::from("group")))
                .filter(|group| !group.is_null())
                .cloned();
            let _ = fixtures.push(Value::from(php_array![
                "fixture" => Value::from(Reference::new(id)),
                "groups" => Value::from(PhpArray::list(groups)),
            ]));
        }

        definition.add_method_call(
            "addFixtures",
            PhpArray::list([Value::from(fixtures)]),
            false,
        )?;
        Ok(())
    }
}
