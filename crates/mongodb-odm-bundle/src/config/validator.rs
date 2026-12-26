//! Port of doctrine/mongodb-odm-bundle's config/validator.php: the unique document validator and the object initializer.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/validator.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("doctrine_odm.mongodb.validator.unique"),
            Some("Symfony\\Bridge\\Doctrine\\Validator\\Constraints\\UniqueEntityValidator"),
        )?
        .tag(
            "validator.constraint_validator",
            php_array!["alias" => "doctrine_odm.mongodb.unique"],
        )?
        .args(php_array![service("doctrine_mongodb")])?;
    services
        .set(
            Some("doctrine_odm.mongodb.validator_initializer"),
            Some("Symfony\\Bridge\\Doctrine\\Validator\\DoctrineInitializer"),
        )?
        .tag("validator.initializer", PhpArray::new())?
        .args(php_array![service("doctrine_mongodb")])?;
    Ok(())
}
