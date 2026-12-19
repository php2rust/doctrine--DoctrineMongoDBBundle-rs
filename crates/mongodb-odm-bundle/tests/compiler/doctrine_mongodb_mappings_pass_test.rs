//! `DoctrineMongoDBMappingsPassTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DependencyInjection/Compiler/DoctrineMongoDBMappingsPassTest.php

use doctrine_mongodb_bundle::dependency_injection::compiler::DoctrineMongoDBMappingsPass;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition};

use crate::di_support::{arr, assert_same, at, method_calls};

/// `SymfonyFileLocator::class`.
const SYMFONY_FILE_LOCATOR: &str = "Doctrine\\Persistence\\Mapping\\Driver\\SymfonyFileLocator";

/// Runs `pass` over a container with the default metadata driver, and
/// gives the driver it adds for `MyNamespace`.
fn process(mut pass: DoctrineMongoDBMappingsPass) -> Definition {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("doctrine_mongodb.odm.default_document_manager", "default")
        .unwrap();
    container
        .register("doctrine_mongodb.odm.default_metadata_driver", None)
        .unwrap();

    pass.process(&mut container).unwrap();

    let chain_driver_def = container
        .get_definition("doctrine_mongodb.odm.default_metadata_driver")
        .unwrap();
    let method_calls = method_calls(&chain_driver_def);
    assert_eq!(method_calls.len(), 1);
    assert_same("addDriver", at(&method_calls[0], 0), "");

    let args = arr(&at(&method_calls[0], 1));
    assert_same("MyNamespace", at(&args, 1), "");
    Definition::from_value(&at(&args, 0)).expect("a Definition")
}

/// The file locator of the driver.
fn locator(driver_def: &Definition) -> Definition {
    Definition::from_value(&driver_def.argument(0).unwrap()).expect("a Definition")
}

/// `$mappings`: the directories and their namespaces.
fn mappings(directory: &str) -> (Vec<(String, String)>, PhpArray) {
    (
        vec![(directory.to_owned(), "MyNamespace".to_owned())],
        php_array! { directory => "MyNamespace" },
    )
}

#[test]
fn testCreateXmlMappingDriver() {
    let (pairs, mappings) = mappings("/path/to/xml");
    let driver_def = process(DoctrineMongoDBMappingsPass::create_xml_mapping_driver(
        &pairs,
        Vec::new(),
        None,
    ));

    assert_eq!(
        driver_def.class().as_deref(),
        Some("Doctrine\\ODM\\MongoDB\\Mapping\\Driver\\XmlDriver")
    );
    let locator_def = locator(&driver_def);
    assert_eq!(locator_def.class().as_deref(), Some(SYMFONY_FILE_LOCATOR));
    assert_same(mappings, locator_def.argument(0).unwrap(), "");
    assert_same(".mongodb.xml", locator_def.argument(1).unwrap(), "");
}

#[test]
fn testCreatePhpMappingDriver() {
    let (pairs, mappings) = mappings("/path/to/php");
    let driver_def = process(DoctrineMongoDBMappingsPass::create_php_mapping_driver(
        &pairs,
        Vec::new(),
        None,
    ));

    assert_eq!(
        driver_def.class().as_deref(),
        Some("Doctrine\\Persistence\\Mapping\\Driver\\PHPDriver")
    );
    let locator_def = locator(&driver_def);
    assert_eq!(locator_def.class().as_deref(), Some(SYMFONY_FILE_LOCATOR));
    assert_same(mappings, locator_def.argument(0).unwrap(), "");
}

#[test]
fn testCreateAttributeMappingDriver() {
    let driver_def = process(
        DoctrineMongoDBMappingsPass::create_attribute_mapping_driver(
            vec!["MyNamespace".to_owned()],
            &["/path/to/attributes".to_owned()],
            Vec::new(),
            None,
        ),
    );

    assert_eq!(
        driver_def.class().as_deref(),
        Some("Doctrine\\ODM\\MongoDB\\Mapping\\Driver\\AttributeDriver")
    );
    assert_same(
        Value::from(php_array!["/path/to/attributes"]),
        driver_def.argument(0).unwrap(),
        "",
    );
}

#[test]
fn testCreateStaticPhpMappingDriver() {
    let driver_def = process(
        DoctrineMongoDBMappingsPass::create_static_php_mapping_driver(
            vec!["MyNamespace".to_owned()],
            &["/path/to/static-php".to_owned()],
            Vec::new(),
            None,
        ),
    );

    assert_eq!(
        driver_def.class().as_deref(),
        Some("Doctrine\\Persistence\\Mapping\\Driver\\StaticPHPDriver")
    );
    assert_same(
        Value::from(php_array!["/path/to/static-php"]),
        driver_def.argument(0).unwrap(),
        "",
    );
}
