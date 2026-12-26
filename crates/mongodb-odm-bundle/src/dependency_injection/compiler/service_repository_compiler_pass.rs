//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\Compiler\ServiceRepositoryCompilerPass:
//! the service locator of the repository services.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DependencyInjection/Compiler/ServiceRepositoryCompilerPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `REPOSITORY_SERVICE_TAG`.
pub const REPOSITORY_SERVICE_TAG: &str = "doctrine_mongodb.odm.repository_service";

/// `final class ServiceRepositoryCompilerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ServiceRepositoryCompilerPass;

impl ServiceRepositoryCompilerPass {
    /// The class name.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\DependencyInjection\\Compiler\\ServiceRepositoryCompilerPass";
}

impl CompilerPassInterface for ServiceRepositoryCompilerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        // when ODM is not enabled
        if !container.has_definition("doctrine_mongodb.odm.container_repository_factory") {
            return Ok(());
        }

        let locator_def =
            container.get_definition("doctrine_mongodb.odm.container_repository_factory")?;

        let mut repo_references = PhpArray::new();
        for (id, _) in container
            .find_tagged_service_ids(REPOSITORY_SERVICE_TAG, false)?
            .iter()
        {
            repo_references.insert(id, Value::from(Reference::new(id)));
        }

        let reference = ServiceLocatorTagPass::register(container, &repo_references, None)?;
        locator_def.replace_argument(0, reference)?;
        Ok(())
    }
}
