//! `DoctrineMongoDBMappingsPassTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DependencyInjection/Compiler/DoctrineMongoDBMappingsPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::compiler::{
    DoctrineMongoDBMappingsPass, MappedNamespace,
};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition};

use crate::di_support::{arr, assert_same, at, method_calls};

/// `SymfonyFileLocator::class`.
const SYMFONY_FILE_LOCATOR: &str = "Doctrine\\Persistence\\Mapping\\Driver\\SymfonyFileLocator";

fn mapped(directory: &str, namespace: &str) -> MappedNamespace {
    MappedNamespace {
        directory: directory.to_owned(),
        namespace: namespace.to_owned(),
    }
}

/// The arguments of the `addDriver()` calls that `pass` adds to the default
/// metadata driver.
fn added_drivers(mut pass: DoctrineMongoDBMappingsPass) -> Vec<PhpArray> {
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
    method_calls(&chain_driver_def)
        .iter()
        .map(|call| {
            assert_same("addDriver", at(call, 0), "");
            arr(&at(call, 1))
        })
        .collect()
}

/// The only driver that `pass` adds, for `MyNamespace`.
fn process(pass: DoctrineMongoDBMappingsPass) -> Definition {
    let added = added_drivers(pass);
    assert_eq!(added.len(), 1);
    assert_same("MyNamespace", at(&added[0], 1), "");
    Definition::from_value(&at(&added[0], 0)).expect("a Definition")
}

/// The file locator of the driver.
fn locator(driver_def: &Definition) -> Definition {
    Definition::from_value(&driver_def.argument(0).unwrap()).expect("a Definition")
}

/// `$mappings`: the directories and their namespaces.
fn mappings(directory: &str) -> (Vec<MappedNamespace>, PhpArray) {
    (
        vec![mapped(directory, "MyNamespace")],
        php_array! { directory => "MyNamespace" },
    )
}

#[test]
fn testCreateXmlMappingDriver() {
    let (mapped, mappings) = mappings("/path/to/xml");
    let driver_def = process(DoctrineMongoDBMappingsPass::create_xml_mapping_driver(
        &mapped,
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
    let (mapped, mappings) = mappings("/path/to/php");
    let driver_def = process(DoctrineMongoDBMappingsPass::create_php_mapping_driver(
        &mapped,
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

fn text(value: &Value) -> Json {
    let text = value.to_php_string().expect("a string");
    Json::from(text.to_string_lossy().into_owned())
}

/// `oracle/recorders/mappings_pass.php` (`scripts/record.sh mappings_pass`):
/// PHP loads a class mapped with directory => namespace, and does not find it
/// in the reverse order. The first is `MappedNamespace`'s.
#[test]
fn the_factories_take_directory_to_namespace_as_in_php() {
    let recorded: Json =
        serde_json::from_str(include_str!("../data/mappings_pass.json")).expect("JSON");
    let cases = recorded["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 4);
    for case in cases {
        let (factory, order) = (&case[0], case[1].as_str().expect("an order"));
        let outcome = &case[3];
        if order == "namespace => directory" {
            assert_eq!(outcome["collection"][0], "throws", "{factory}");
            continue;
        }
        assert_eq!(outcome["collection"], "from_file", "{factory}");

        let string = |value: &Json| value.as_str().expect("a string").to_owned();
        let mappings: Vec<MappedNamespace> = case[2]
            .as_array()
            .expect("the map")
            .iter()
            .map(|pair| mapped(&string(&pair[0]), &string(&pair[1])))
            .collect();
        let create = if factory == "xml" {
            DoctrineMongoDBMappingsPass::create_xml_mapping_driver
        } else {
            DoctrineMongoDBMappingsPass::create_php_mapping_driver
        };
        let calls: Vec<Json> = added_drivers(create(&mappings, Vec::new(), None))
            .iter()
            .map(|arguments| {
                let driver = Definition::from_value(&at(arguments, 0)).expect("a Definition");
                let locator = locator(&driver);
                let map: Vec<Json> = arr(&locator.argument(0).unwrap())
                    .iter()
                    .map(|(directory, namespace)| {
                        json!([text(&Value::from(directory.clone())), text(namespace)])
                    })
                    .collect();
                json!([
                    "addDriver",
                    driver.class(),
                    locator.class(),
                    map,
                    text(&locator.argument(1).unwrap()),
                    text(&at(arguments, 1)),
                ])
            })
            .collect();
        assert_eq!(outcome["calls"], Json::from(calls), "{factory}");
    }
}
