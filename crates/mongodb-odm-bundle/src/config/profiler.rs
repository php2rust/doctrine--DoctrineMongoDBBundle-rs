//! Port of doctrine/mongodb-odm-bundle's config/profiler.php: the data collector and its command logger.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/profiler.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("doctrine_mongodb.odm.data_collector.command_logger"),
        Some("Doctrine\\ODM\\MongoDB\\APM\\CommandLogger"),
    )?;
    services
        .set(
            Some("doctrine_mongodb.odm.data_collector"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\DataCollector\\CommandDataCollector"),
        )?
        .args(php_array![service(
            "doctrine_mongodb.odm.data_collector.command_logger"
        )])?;
    Ok(())
}
