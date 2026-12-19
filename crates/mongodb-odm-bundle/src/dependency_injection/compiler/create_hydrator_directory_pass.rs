//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\Compiler\CreateHydratorDirectoryPass:
//! creates the hydrator directory while the container is compiled.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DependencyInjection/Compiler/CreateHydratorDirectoryPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::create_directory;

/// `final class CreateHydratorDirectoryPass implements CompilerPassInterface`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CreateHydratorDirectoryPass;

impl CreateHydratorDirectoryPass {
    /// The class name.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\DependencyInjection\\Compiler\\CreateHydratorDirectoryPass";
}

impl CompilerPassInterface for CreateHydratorDirectoryPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        create_directory(
            container,
            "doctrine_mongodb.odm.hydrator_dir",
            "doctrine_mongodb.odm.auto_generate_hydrator_classes",
            "Hydrator",
        )
    }
}
