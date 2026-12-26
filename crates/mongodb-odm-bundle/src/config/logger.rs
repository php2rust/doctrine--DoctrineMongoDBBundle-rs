//! Port of doctrine/mongodb-odm-bundle's config/logger.php: the command loggers and their registry.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/logger.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("doctrine_mongodb.odm.command_logger_registry"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\APM\\CommandLoggerRegistry"),
        )?
        .public()?
        .args(php_array![tagged_iterator(
            "doctrine_mongodb.odm.command_logger",
            None,
            PhpArray::new(),
            true
        )])?;
    services
        .set(
            Some("doctrine_mongodb.odm.stopwatch_command_logger"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\APM\\StopwatchCommandLogger"),
        )?
        .args(php_array![service("debug.stopwatch").null_on_invalid()])?;
    services
        .set(
            Some("doctrine_mongodb.odm.psr_command_logger"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\APM\\PSRCommandLogger"),
        )?
        .tag("monolog.logger", php_array!["channel" => "doctrine"])?
        .args(php_array![service("logger").null_on_invalid()])?;
    Ok(())
}
