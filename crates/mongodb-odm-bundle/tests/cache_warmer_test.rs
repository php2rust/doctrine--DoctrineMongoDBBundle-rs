//! The cache warmers. Upstream's other tests look for the files PHP
//! generates; here a warmer only creates its directory.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/CacheWarmer/HydratorCacheWarmerTest.php
//! Upstream: doctrine/mongodb-odm-bundle tests/CacheWarmer/PersistentCollectionCacheWarmerTest.php
//! Upstream: doctrine/mongodb-odm-bundle tests/CacheWarmer/ProxyCacheWarmerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the warmers share the container (Arc)"
)]

use std::sync::Arc;
use std::{env, fs, process};

use doctrine_mongodb_bundle::cache_warmer::{CacheWarmer, Kind};
use php_value::Value;
use php2rust_doctrine_mongodb_odm::configuration::AUTOGENERATE_ALWAYS;
use rstest::rstest;
use symfony_dependency_injection::Container;

/// The container with the warmer's parameters.
fn container(directory: &str, mode: i64) -> Arc<Container> {
    let container = Container::new(None);
    for kind in ["proxy", "hydrator", "persistent_collection"] {
        container
            .set_parameter(
                &format!("doctrine_mongodb.odm.{kind}_dir"),
                Value::from(directory),
            )
            .unwrap();
        container
            .set_parameter(
                &format!("doctrine_mongodb.odm.auto_generate_{kind}_classes"),
                Value::Int(mode),
            )
            .unwrap();
    }
    container
}

#[rstest]
#[case::proxy(Kind::Proxy)]
#[case::hydrator(Kind::Hydrator)]
#[case::persistent_collection(Kind::PersistentCollection)]
fn testWarmerNotOptional(#[case] kind: Kind) {
    let warmer = CacheWarmer::new(kind, container("/tmp", AUTOGENERATE_ALWAYS));

    assert!(!warmer.is_optional());
}

#[rstest]
#[case::hydrator(Kind::Hydrator)]
#[case::persistent_collection(Kind::PersistentCollection)]
fn warmer_creates_its_directory(#[case] kind: Kind) {
    let parent = env::temp_dir().join(format!("odm-warmer-{}-{kind:?}", process::id()));
    let directory = parent.join("a").join("b");
    let warmer = CacheWarmer::new(
        kind,
        container(&directory.to_string_lossy(), AUTOGENERATE_ALWAYS),
    );

    assert_eq!(warmer.warm_up("meh", None).unwrap(), Vec::<String>::new());
    assert!(directory.is_dir());
    fs::remove_dir_all(parent).unwrap();
}
