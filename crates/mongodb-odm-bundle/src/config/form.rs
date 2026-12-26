//! Port of doctrine/mongodb-odm-bundle's config/form.php: the document form type and the type guesser.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/form.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("form.type.mongodb_document"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Form\\Type\\DocumentType"),
        )?
        .tag("form.type", php_array!["alias" => "document"])?
        .args(php_array![service("doctrine_mongodb")])?;
    services
        .set(
            Some("form.type_guesser.doctrine.mongodb"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Form\\DoctrineMongoDBTypeGuesser"),
        )?
        .tag("form.type_guesser", PhpArray::new())?
        .args(php_array![service("doctrine_mongodb")])?;
    Ok(())
}
