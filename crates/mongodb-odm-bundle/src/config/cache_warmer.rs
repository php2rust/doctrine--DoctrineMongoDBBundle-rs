//! Port of doctrine/mongodb-odm-bundle's `config/cache_warmer.php`: the proxy, hydrator and persistent collection cache warmers.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle config/cache_warmer.php

#![expect(clippy::doc_markdown, reason = "the Upstream line names a file")]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $containerConfigurator): void { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("doctrine_mongodb.odm.proxy_cache_warmer"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\CacheWarmer\\ProxyCacheWarmer"),
        )?
        .tag("kernel.cache_warmer", php_array!["priority" => 25])?
        .args(php_array![service("service_container")])?;
    services
        .set(
            Some("doctrine_mongodb.odm.hydrator_cache_warmer"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\CacheWarmer\\HydratorCacheWarmer"),
        )?
        .tag("kernel.cache_warmer", php_array!["priority" => 25])?
        .args(php_array![service("service_container")])?;
    services
        .set(
            Some("doctrine_mongodb.odm.persistent_collection_cache_warmer"),
            Some("Doctrine\\Bundle\\MongoDBBundle\\CacheWarmer\\PersistentCollectionCacheWarmer"),
        )?
        .tag("kernel.cache_warmer", php_array!["priority" => 25])?
        .args(php_array![service("service_container")])?;
    Ok(())
}
