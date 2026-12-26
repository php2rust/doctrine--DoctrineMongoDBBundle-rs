//! The cache warmers. Upstream's tests look for the classes PHP
//! generates; here a warmer that would generate them loads the metadata of
//! the documents, and the tests look for that.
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

use php2rs_compatibility_tools::value::Value;
use php2rs_doctrine_mongodb_odm::configuration::{
    AUTOGENERATE_ALWAYS, AUTOGENERATE_EVAL, AUTOGENERATE_FILE_NOT_EXISTS, AUTOGENERATE_NEVER,
};
use php2rs_doctrine_mongodb_odm_bundle::cache_warmer::{CacheWarmer, Kind};
use php2rs_doctrine_persistence::mapping::AbstractClassMetadataFactory as _;
use rstest::rstest;
use symfony_dependency_injection::Container;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;

use crate::test_case::{
    COLLECTIONS, RegistryMock, VALIDATOR_DOCUMENT, VALIDATOR_EMBEDDED_DOCUMENT,
    create_test_document_manager, declare_cache, declare_validator,
};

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

/// How many classes the metadata of is loaded after `warmUp('meh')` in
/// this generation mode, for the documents of upstream's test.
fn warm_up(kind: Kind, mode: i64) -> usize {
    let documents: &[&str] = if kind == Kind::PersistentCollection {
        declare_cache();
        &[COLLECTIONS]
    } else {
        declare_validator();
        &[VALIDATOR_DOCUMENT, VALIDATOR_EMBEDDED_DOCUMENT]
    };
    let dm = create_test_document_manager("bundle_warmer", documents);
    let container = container(&env::temp_dir().to_string_lossy(), mode);
    let registry = ManagerRegistryObject::value(
        "Doctrine\\Bundle\\MongoDBBundle\\ManagerRegistry",
        &[],
        Arc::new(RegistryMock {
            name: "default",
            dm: Arc::clone(&dm),
        }),
        Vec::new(),
    );
    container.set("doctrine_mongodb", Some(registry)).unwrap();

    CacheWarmer::new(kind, container)
        .warm_up("meh", None)
        .unwrap();
    dm.get_metadata_factory().get_loaded_metadata().len()
}

#[rstest]
#[case::proxy(Kind::Proxy, AUTOGENERATE_FILE_NOT_EXISTS, 2)]
#[case::hydrator(Kind::Hydrator, AUTOGENERATE_NEVER, 2)]
#[case::persistent_collection(Kind::PersistentCollection, AUTOGENERATE_NEVER, 1)]
fn testWarmerExecuted(#[case] kind: Kind, #[case] mode: i64, #[case] documents: usize) {
    assert_eq!(documents, warm_up(kind, mode));
}

#[rstest]
#[case::proxy(Kind::Proxy, &[AUTOGENERATE_EVAL])]
#[case::hydrator(
    Kind::Hydrator,
    &[AUTOGENERATE_ALWAYS, AUTOGENERATE_EVAL, AUTOGENERATE_FILE_NOT_EXISTS]
)]
#[case::persistent_collection(
    Kind::PersistentCollection,
    &[AUTOGENERATE_ALWAYS, AUTOGENERATE_EVAL, AUTOGENERATE_FILE_NOT_EXISTS]
)]
fn testWarmerNotExecuted(#[case] kind: Kind, #[case] modes: &[i64]) {
    for mode in modes {
        assert_eq!(0, warm_up(kind, *mode));
    }
}
