//! Port of doctrine/mongodb-odm-bundle's config/command.php: the `doctrine:mongodb:*` commands.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/command.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_locator,
};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's file, service by service")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.clear_metadata_cache"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\ClearMetadataCacheDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:cache:clear-metadata"],
        )?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.encryption_diagnostic"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\Encryption\\DiagnosticCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:encryption:diagnostic"],
        )?
        .args(php_array![tagged_locator(
            "doctrine_mongodb.connection_diagnostic",
            Some("name"),
            PhpArray::new(),
            true
        )])?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.encryption_dump_fields_map"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\Encryption\\DumpFieldsMapCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:encryption:dump-fields-map"],
        )?
        .args(php_array![service("doctrine_mongodb")])?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.create_schema"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\CreateSchemaDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:schema:create"],
        )?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.drop_schema"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\DropSchemaDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:schema:drop"],
        )?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.generate_hydrators"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\GenerateHydratorsDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:generate:hydrators"],
        )?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.generate_proxies"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\GenerateProxiesDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:generate:proxies"],
        )?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.info"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\InfoDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:mapping:info"],
        )?
        .args(php_array![service("doctrine_mongodb")])?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.load_data_fixtures"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\LoadDataFixturesDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:fixtures:load"],
        )?
        .args(php_array![
            service("doctrine_mongodb"),
            service("doctrine_mongodb.odm.symfony.fixtures.loader")
        ])?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.query"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\QueryDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:query"],
        )?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.shard"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\ShardDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:schema:shard"],
        )?;
    services
        .set(
            Some("doctrine_mongodb.odm.command.update_schema"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\Command\\UpdateSchemaDoctrineODMCommand"),
        )?
        .tag(
            "console.command",
            php_array!["command" => "doctrine:mongodb:schema:update"],
        )?;
    Ok(())
}
