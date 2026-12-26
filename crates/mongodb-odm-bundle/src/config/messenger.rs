//! Port of doctrine/mongodb-odm-bundle's config/messenger.php: the worker subscriber `DoctrineMongoDBExtension` loads when symfony/messenger is
//! installed.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/messenger.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("doctrine_mongodb.messenger.event_subscriber.doctrine_clear_document_manager"),
            Some(
                "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineClearEntityManagerWorkerSubscriber",
            ),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .args(php_array![service("doctrine_mongodb")])?;
    Ok(())
}
