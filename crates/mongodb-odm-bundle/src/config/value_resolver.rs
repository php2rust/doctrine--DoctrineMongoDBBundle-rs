//! Port of doctrine/mongodb-odm-bundle's `config/value_resolver.php`: the document value resolver.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/value_resolver.php

#![expect(clippy::doc_markdown, reason = "the Upstream line names a file")]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("doctrine_mongodb.odm.entity_value_resolver"),
            Some("Symfony\\Bridge\\Doctrine\\ArgumentResolver\\EntityValueResolver"),
        )?
        .args(php_array![
            service("doctrine_mongodb"),
            service("doctrine_mongodb.odm.document_value_resolver.expression_language")
                .ignore_on_invalid()
        ])?;
    services.set(
        Some("doctrine_mongodb.odm.document_value_resolver.expression_language"),
        Some("Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage"),
    )?;
    services
        .set(
            Some("doctrine_mongodb.odm.document_value_resolver"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\ArgumentResolver\\DocumentValueResolver"),
        )?
        .tag("controller.argument_value_resolver", php_array!["name" => "Doctrine\\Bundle\\MongoDBBundle\\ArgumentResolver\\DocumentValueResolver", "priority" => 110])?
        .args(php_array![service("doctrine_mongodb.odm.entity_value_resolver")])?;
    Ok(())
}
