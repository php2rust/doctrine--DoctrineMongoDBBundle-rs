//! Port of Doctrine\Bundle\MongoDBBundle\DoctrineMongoDBBundle: the
//! bundle, which registers the compiler passes and the command loggers.
//!
//! The security `mongodb` user provider (`EntityFactory`) is added with the
//! feature `security-bundle`, the profiler's panel with the feature
//! `web-profiler`. There is no proxy autoloader: the ODM port generates no proxy classes.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DoctrineMongoDBBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "a bundle's extension and passes are shared as an Arc, as http-kernel's Bundle and the container hold them"
)]

use std::sync::Arc;

use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};
use symfony_doctrine_bridge::dependency_injection::compiler_pass::{
    DoctrineValidationPass, RegisterEventListenersAndSubscribersPass,
};
#[cfg(feature = "security-bundle")]
use symfony_doctrine_bridge::dependency_injection::security::user_provider::EntityFactory;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
#[cfg(feature = "security-bundle")]
use symfony_security_bundle::dependency_injection::SecurityExtension;

use crate::apm::CommandLoggerRegistry;
use crate::dependency_injection::DoctrineMongoDBExtension;
use crate::dependency_injection::compiler::{
    CreateHydratorDirectoryPass, CreateProxyDirectoryPass, FixturesCompilerPass,
    ServiceRepositoryCompilerPass,
};
use crate::services::{self, ServiceObject, error};
#[cfg(feature = "web-profiler")]
use crate::views;

/// `class DoctrineMongoDBBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DoctrineMongoDBBundle;

impl DoctrineMongoDBBundle {
    /// `DoctrineMongoDBBundle::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\DoctrineMongoDBBundle";

    /// `new DoctrineMongoDBBundle()`; `getPath()` is the package's
    /// directory under `vendor://`.
    pub fn new() -> Bundle<Self> {
        #[cfg(feature = "web-profiler")]
        views::install();
        Bundle::new(Self::CLASS, Self).with_path("vendor://doctrine/mongodb-odm-bundle")
    }
}

/// `$this->container->get('doctrine_mongodb.odm.command_logger_registry')`.
fn command_logger_registry(
    bundle: &Bundle<DoctrineMongoDBBundle>,
) -> Result<Arc<CommandLoggerRegistry>> {
    bundle
        .container()
        .map(|container| {
            container.get(
                "doctrine_mongodb.odm.command_logger_registry",
                InvalidBehavior::Exception,
            )
        })
        .transpose()?
        .flatten()
        .as_ref()
        .and_then(ServiceObject::<CommandLoggerRegistry>::of)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Other("Error".to_owned()),
                "Call to a member function register() on null",
            )
        })
}

impl BundleSubclass for DoctrineMongoDBBundle {
    fn file_name(&self) -> String {
        "vendor://doctrine/mongodb-odm-bundle/src/DoctrineMongoDBBundle.php".to_owned()
    }

    fn build(_bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // Rust only: the bundle's run-time classes get their Rust
        // constructors, as PHP's autoloader finds them once the bundle is
        // installed.
        let mut classes = (*container.class_registry()).clone();
        classes.adopt_implementations(&services::run_time_classes());
        container.set_class_registry(Arc::new(classes));

        for (pass, type_) in [
            (
                Pass::new(RegisterEventListenersAndSubscribersPass::new(
                    "doctrine_mongodb.odm.connections",
                    "doctrine_mongodb.odm.%s_connection.event_manager",
                    "doctrine_mongodb.odm",
                )),
                PassType::BeforeOptimization,
            ),
            (
                Pass::new(CreateProxyDirectoryPass),
                PassType::BeforeRemoving,
            ),
            (
                Pass::new(CreateHydratorDirectoryPass),
                PassType::BeforeRemoving,
            ),
            (
                Pass::new(DoctrineValidationPass::new("mongodb")),
                PassType::BeforeOptimization,
            ),
            (
                Pass::new(ServiceRepositoryCompilerPass),
                PassType::BeforeOptimization,
            ),
            (
                Pass::new(FixturesCompilerPass),
                PassType::BeforeOptimization,
            ),
        ] {
            container.add_compiler_pass(pass, type_, 0)?;
        }

        #[cfg(feature = "security-bundle")]
        if container.has_extension("security") {
            let security = container.get_extension("security")?;
            if let Some(security) = SecurityExtension::of(&*security) {
                security.add_user_provider_factory(Arc::new(EntityFactory::new(
                    "mongodb",
                    "doctrine_mongodb.odm.security.user.provider",
                )));
            }
        }
        Ok(())
    }

    fn get_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(DoctrineMongoDBExtension::new())))
    }

    fn boot(bundle: &Bundle<Self>) -> Result<()> {
        let registry = bundle
            .container()
            .map(|container| container.get("doctrine_mongodb", InvalidBehavior::Exception))
            .transpose()?
            .flatten()
            .as_ref()
            .and_then(ManagerRegistryObject::of)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::Other("AssertionError".to_owned()),
                    "assert($registry instanceof ManagerRegistry)",
                )
            })?;

        // registerAutoloader($registry->getManager())
        registry.get_manager(None).map_err(|e| error(&e))?;
        command_logger_registry(bundle)?.register();
        Ok(())
    }

    fn shutdown(bundle: &Bundle<Self>) -> Result<()> {
        command_logger_registry(bundle)?.unregister();
        Ok(())
    }
}
