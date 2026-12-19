//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\Compiler\CreateProxyDirectoryPass:
//! creates the proxy directory while the container is compiled.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DependencyInjection/Compiler/CreateProxyDirectoryPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::create_directory;

/// `final class CreateProxyDirectoryPass implements CompilerPassInterface`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CreateProxyDirectoryPass;

impl CreateProxyDirectoryPass {
    /// The class name.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\DependencyInjection\\Compiler\\CreateProxyDirectoryPass";
}

impl CompilerPassInterface for CreateProxyDirectoryPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        create_directory(
            container,
            "doctrine_mongodb.odm.proxy_dir",
            "doctrine_mongodb.odm.auto_generate_proxy_classes",
            "Proxy",
        )
    }
}
