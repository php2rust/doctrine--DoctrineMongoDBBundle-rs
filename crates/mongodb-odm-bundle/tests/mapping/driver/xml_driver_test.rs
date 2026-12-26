//! `XmlDriverTest`, with the tests of its `AbstractDriverTestCase`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Mapping/Driver/XmlDriverTest.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Mapping/Driver/AbstractDriverTestCase.php

#![expect(clippy::disallowed_types, reason = "a driver shares its locator (Arc)")]

use std::sync::Arc;

use php2rs_doctrine_mongodb_odm_bundle::mapping::driver::XmlDriver;
use php2rs_doctrine_persistence::mapping::driver::FileLocator;

use crate::di_support::dir;

const FILE_EXTENSION: &str = ".mongodb.xml";
const NAMESPACE: &str = "MyNamespace\\MyBundle\\Document";

/// `getFixtureDir()`, when `upstream/` is fetched.
fn fixture_dir() -> Option<String> {
    let tests = dir()?.strip_suffix("/DependencyInjection").unwrap();
    Some(format!("{tests}/Mapping/Driver/Fixtures/xml"))
}

/// `getDriverLocator($this->getDriver($paths))`.
fn locator(paths: &[(&str, &str)]) -> Arc<dyn FileLocator> {
    let paths: Vec<_> = paths
        .iter()
        .map(|&(path, namespace)| (path.to_owned(), namespace.to_owned()))
        .collect();
    XmlDriver::create(&paths, FILE_EXTENSION)
        .unwrap()
        .get_locator()
}

/// `expectException(MappingException::class)`.
fn assert_mapping_exception(locator: &dyn FileLocator, class: &str) {
    let error = locator.find_mapping_file(class).unwrap_err();
    assert_eq!(
        error.class,
        "Doctrine\\Persistence\\Mapping\\MappingException"
    );
}

#[test]
fn testFindMappingFile() {
    let Some(dir) = fixture_dir() else { return };
    let locator = locator(&[
        ("foo", "MyNamespace\\MyBundle\\DocumentFoo"),
        (&dir, NAMESPACE),
    ]);

    assert_eq!(
        format!("{dir}/Foo{FILE_EXTENSION}"),
        locator
            .find_mapping_file("MyNamespace\\MyBundle\\Document\\Foo")
            .unwrap()
    );
}

#[test]
fn testFindMappingFileInSubnamespace() {
    let Some(dir) = fixture_dir() else { return };
    let locator = locator(&[(&dir, NAMESPACE)]);

    assert_eq!(
        format!("{dir}/Foo.Bar{FILE_EXTENSION}"),
        locator
            .find_mapping_file("MyNamespace\\MyBundle\\Document\\Foo\\Bar")
            .unwrap()
    );
}

#[test]
fn testFindMappingFileNamespacedFoundFileNotFound() {
    let Some(dir) = fixture_dir() else { return };
    let locator = locator(&[(&dir, NAMESPACE)]);

    assert_mapping_exception(&*locator, "MyNamespace\\MyBundle\\Document\\Missing");
}

#[test]
fn testFindMappingNamespaceNotFound() {
    let Some(dir) = fixture_dir() else { return };
    let locator = locator(&[(&dir, NAMESPACE)]);

    assert_mapping_exception(&*locator, "MyOtherNamespace\\MyBundle\\Document\\Foo");
}
