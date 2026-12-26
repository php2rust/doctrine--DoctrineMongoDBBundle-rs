//! Port of doctrine/mongodb-odm-bundle's config/mongodb.php: the registry and the services all document managers share.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/mongodb.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::argument::AbstractArgument;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.alias(
        "Doctrine\\ODM\\MongoDB\\DocumentManager",
        "doctrine_mongodb.odm.document_manager",
    )?;
    services.alias(
        "Doctrine\\Bundle\\MongoDBBundle\\ManagerRegistry",
        "doctrine_mongodb",
    )?;
    services
        .set(
            Some("doctrine_mongodb.odm.connection.event_manager"),
            Some("Symfony\\Bridge\\Doctrine\\ContainerAwareEventManager"),
        )?
        .r#abstract(true)?
        .args(php_array![service("service_container")])?;
    services
        .set(
            Some("doctrine_mongodb.odm.container_repository_factory"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Repository\\ContainerRepositoryFactory"),
        )?
        .args(php_array![AbstractArgument::new("service locator")])?;
    services
        .set(
            Some("doctrine_mongodb.odm.manager_configurator.abstract"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\ManagerConfigurator"),
        )?
        .r#abstract(true)?
        .args(php_array![AbstractArgument::new("enabled filters")])?;
    services
        .set(
            Some("doctrine_mongodb.odm.security.user.provider"),
            Some("Symfony\\Bridge\\Doctrine\\Security\\User\\EntityUserProvider"),
        )?
        .r#abstract(true)?
        .args(php_array![service("doctrine_mongodb")])?;
    services
        .set(
            Some("doctrine_mongodb"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\ManagerRegistry"),
        )?
        .public()?
        .args(php_array![
            "MongoDB",
            "%doctrine_mongodb.odm.connections%",
            "%doctrine_mongodb.odm.document_managers%",
            "%doctrine_mongodb.odm.default_connection%",
            "%doctrine_mongodb.odm.default_document_manager%",
            AbstractArgument::new("Proxy Interface Name"),
            service("service_container")
        ])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.set(
        Some("doctrine_mongodb.odm.listeners.resolve_target_document"),
        Some("Doctrine\\ODM\\MongoDB\\Tools\\ResolveTargetDocumentListener"),
    )?;
    services.set(
        Some("doctrine_mongodb.odm.symfony.fixtures.loader"),
        Some("Doctrine\\Bundle\\MongoDBBundle\\Loader\\SymfonyFixturesLoader"),
    )?;
    Ok(())
}
