//! `YamlMongoDBExtensionTest`: the tests of `AbstractMongoDBExtensionTestCase`
//! on the `Fixtures/config/yml` files, loaded with symfony-rs's
//! `YamlFileLoader`. (`XmlMongoDBExtensionTest`, the other subclass, needs
//! the XML loader that Symfony 8 removed.)
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DependencyInjection/AbstractMongoDBExtensionTestCase.php
//! Upstream: doctrine/mongodb-odm-bundle tests/DependencyInjection/YamlMongoDBExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the loader and its locator are shared as an Arc, as symfony-config holds them"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm::configuration::AUTOGENERATE_NEVER;
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::DoctrineMongoDBExtension;
use symfony_config::file_locator::FileLocator;
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_dependency_injection::loader::{IgnoreErrors, YamlFileLoader, shared};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

use crate::di_support::{
    FIXTURES, arr, assert_equals, assert_same, at, bundles, container, dir, method_calls, reference,
};
use crate::doctrine_mongodb_extension_test::build_configuration;

/// `Client::class`.
const CLIENT: &str = "MongoDB\\Client";
/// `DocumentManager::class`.
const DOCUMENT_MANAGER: &str = "Doctrine\\ODM\\MongoDB\\DocumentManager";
/// The namespace of the test filters.
const FILTERS: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Filter";

/// `getContainer($bundle)`; `None` when `upstream/` is not fetched.
fn get_container(bundle: &str) -> Option<ContainerBuilder> {
    let dir = dir()?;
    let (map, metadata_map) = bundles(&[bundle]);
    Some(container(&php_array![
        "kernel.bundles" => map,
        "kernel.bundles_metadata" => metadata_map,
        "kernel.cache_dir" => dir,
        "kernel.compiled_classes" => php_array![],
        "kernel.debug" => false,
        "kernel.environment" => "test",
        "kernel.name" => "kernel",
        "kernel.root_dir" => dir,
        "kernel.project_dir" => dir,
        "kernel.container_class" => "Symfony\\Component\\DependencyInjection\\Container",
    ]))
}

/// `loadFromFile($container, $file)`.
fn load_from_file(container: ContainerBuilder, file: &str) -> ContainerBuilder {
    let dir = dir().expect("upstream/");
    let shared = shared(container);
    let load_yaml = YamlFileLoader::new(
        shared.clone(),
        Arc::new(FileLocator::new([format!("{dir}/Fixtures/config/yml")])),
        None,
        false,
    );
    load_yaml
        .file_loader()
        .import(
            &Value::from(format!("{file}.{{yml}}")),
            None,
            IgnoreErrors::Bool(false),
            None,
            &Value::Null,
        )
        .unwrap();
    drop(load_yaml);
    Arc::try_unwrap(shared)
        .unwrap_or_else(|_| panic!("the loader kept the container"))
        .into_inner()
        .unwrap()
}

/// `setOptimizationPasses([])`, `setRemovingPasses([])` and `compile()`.
fn compile(container: &mut ContainerBuilder) {
    let config = container.get_compiler_pass_config();
    config.set_optimization_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    container.compile(false).unwrap();
}

/// The container of a test: the extension registered, the file loaded and
/// the container compiled.
fn compiled(file: &str) -> Option<ContainerBuilder> {
    let mut container = get_container("XmlBundle")?;
    container.register_extension(Arc::new(DoctrineMongoDBExtension::new()));
    let mut container = load_from_file(container, file);
    compile(&mut container);
    Some(container)
}

/// The assertions on a connection; gives its driver options.
#[track_caller]
fn assert_connection(container: &ContainerBuilder, name: &str, server: Value) -> PhpArray {
    let definition = container
        .get_definition(&format!("doctrine_mongodb.odm.{name}_connection"))
        .unwrap();
    assert_eq!(definition.class().as_deref(), Some(CLIENT));

    let arguments = definition.arguments();
    assert_equals(server, at(&arguments, 0), "");
    assert_equals(php_array![], at(&arguments, 1), "");
    let driver_options = arr(&at(&arguments, 2));
    assert_same(
        php_array!["root" => "array", "document" => "array"],
        at(&driver_options, "typeMap"),
        "",
    );
    driver_options
}

/// The assertions on a document manager.
#[track_caller]
fn assert_document_manager(container: &ContainerBuilder, name: &str, connection: &str) {
    let definition = container
        .get_definition(&format!("doctrine_mongodb.odm.{name}_document_manager"))
        .unwrap();
    assert_eq!(definition.class().as_deref(), Some(DOCUMENT_MANAGER));
    assert_equals(
        php_array![DOCUMENT_MANAGER, "create"],
        definition.factory(),
        "",
    );
    assert!(definition.has_tag("doctrine_mongodb.odm.document_manager"));

    let arguments = definition.arguments();
    for (index, id) in [
        format!("doctrine_mongodb.odm.{connection}_connection"),
        format!("doctrine_mongodb.odm.{name}_configuration"),
    ]
    .into_iter()
    .enumerate()
    {
        let argument = at(&arguments, i64::try_from(index).unwrap());
        assert_eq!(Reference::from_value(&argument).unwrap().id(), id);
    }
}

/// `(string) $container->getAlias($id)`, compared.
#[track_caller]
fn assert_alias(container: &ContainerBuilder, id: &str, expected: &str) {
    assert_eq!(container.get_alias(id).unwrap().id(), expected);
}

#[test]
fn testDependencyInjectionConfigurationDefaults() {
    let Some(mut container) = get_container("XmlBundle") else {
        return;
    };
    let loader = DoctrineMongoDBExtension::new();

    loader
        .load(&[build_configuration(&php_array![])], &mut container)
        .unwrap();

    assert_equals(
        "MongoDBODMProxies",
        container
            .get_parameter("doctrine_mongodb.odm.proxy_namespace")
            .unwrap(),
        "",
    );
    // self::useNativeLazyObject() is true on the pinned PHP and ODM.
    assert_equals(
        AUTOGENERATE_NEVER,
        container
            .get_parameter("doctrine_mongodb.odm.auto_generate_proxy_classes")
            .unwrap(),
        "",
    );

    let config = build_configuration(&php_array![
        "proxy_namespace" => "MyProxies",
        "auto_generate_proxy_classes" => true,
        "connections" => php_array!["default" => php_array![]],
        "document_managers" => php_array!["default" => php_array![]],
    ]);
    loader.load(&[config], &mut container).unwrap();

    assert_equals(
        "MyProxies",
        container
            .get_parameter("doctrine_mongodb.odm.proxy_namespace")
            .unwrap(),
        "",
    );
    assert_equals(
        false,
        container
            .get_parameter("doctrine_mongodb.odm.auto_generate_proxy_classes")
            .unwrap(),
        "",
    );

    assert_connection(&container, "default", Value::Null);
    assert_document_manager(&container, "default", "default");
}

#[test]
fn testSingleDocumentManagerConfiguration() {
    let Some(mut container) = get_container("XmlBundle") else {
        return;
    };
    let config = php_array![
        "connections" => php_array![
            "default" => php_array![
                "server" => "mongodb://localhost:27017",
                "options" => php_array![],
                "driver_options" => php_array!["context" => "my_context"],
            ],
        ],
        "document_managers" => php_array!["default" => php_array![]],
    ];
    DoctrineMongoDBExtension::new()
        .load(&[config], &mut container)
        .unwrap();

    let driver_options =
        assert_connection(&container, "default", "mongodb://localhost:27017".into());
    assert_equals(reference("my_context"), at(&driver_options, "context"), "");
    assert_document_manager(&container, "default", "default");
}

#[test]
fn testLoadSimpleSingleConnection() {
    let Some(container) = compiled("mongodb_service_simple_single_connection") else {
        return;
    };

    assert_connection(&container, "default", "mongodb://localhost:27017".into());

    let definition = container
        .get_definition("doctrine_mongodb.odm.default_configuration")
        .unwrap();
    let call = method_calls(&definition)
        .into_iter()
        .find(|call| at(call, 0).identical(&Value::from("setDefaultDB")))
        .expect("setDefaultDB");
    assert_equals("mydb", at(&arr(&at(&call, 1)), 0), "");

    assert_document_manager(&container, "default", "default");
    assert_alias(
        &container,
        "doctrine_mongodb.odm.document_manager",
        "doctrine_mongodb.odm.default_document_manager",
    );
    assert_alias(
        &container,
        "doctrine_mongodb.odm.event_manager",
        "doctrine_mongodb.odm.default_connection.event_manager",
    );
}

#[test]
fn testLoadSingleConnection() {
    let Some(container) = compiled("mongodb_service_single_connection") else {
        return;
    };

    assert_connection(&container, "default", "mongodb://localhost:27017".into());
    assert_document_manager(&container, "default", "default");
    assert_alias(
        &container,
        "doctrine_mongodb.odm.document_manager",
        "doctrine_mongodb.odm.default_document_manager",
    );
    assert_alias(
        &container,
        "doctrine_mongodb.odm.event_manager",
        "doctrine_mongodb.odm.default_connection.event_manager",
    );
}

#[test]
fn testLoadMultipleConnections() {
    let Some(container) = compiled("mongodb_service_multiple_connections") else {
        return;
    };

    assert_connection(&container, "conn1", "mongodb://localhost:27017".into());
    assert_document_manager(&container, "dm1", "conn1");
    assert_connection(&container, "conn2", "mongodb://localhost:27017".into());
    assert_document_manager(&container, "dm2", "conn2");
    assert_alias(
        &container,
        "doctrine_mongodb.odm.document_manager",
        "doctrine_mongodb.odm.dm2_document_manager",
    );
    assert_alias(
        &container,
        "doctrine_mongodb.odm.event_manager",
        "doctrine_mongodb.odm.conn2_connection.event_manager",
    );
}

/// The driver and the namespace that `mappings: {$bundle: $mapping}` adds
/// to the metadata driver.
#[track_caller]
fn assert_mapping_detection(bundle: &str, mapping: Value, driver: &str) {
    let Some(mut container) = get_container(bundle) else {
        return;
    };
    let config = build_configuration(&php_array![
        "document_managers" => php_array![
            "default" => php_array!["mappings" => php_array! { bundle => mapping }],
        ],
    ]);
    DoctrineMongoDBExtension::new()
        .load(&[config], &mut container)
        .unwrap();

    let definition = container
        .get_definition("doctrine_mongodb.odm.default_metadata_driver")
        .unwrap();
    let calls = method_calls(&definition);
    let arguments = arr(&at(&calls[0], 1));
    assert_eq!(
        Reference::from_value(&at(&arguments, 0)).unwrap().id(),
        driver
    );
    assert_equals(
        format!("{FIXTURES}\\Bundles\\{bundle}\\Document"),
        at(&arguments, 1),
        "",
    );
}

#[test]
fn testXmlBundleMappingDetection() {
    assert_mapping_detection(
        "XmlBundle",
        php_array![].into(),
        "doctrine_mongodb.odm.default_xml_metadata_driver",
    );
}

#[test]
fn testNewBundleStructureXmlBundleMappingDetection() {
    assert_mapping_detection(
        "NewXmlBundle",
        php_array![].into(),
        "doctrine_mongodb.odm.default_xml_metadata_driver",
    );
}

#[test]
fn testAttributesBundleMappingDetection() {
    assert_mapping_detection(
        "AttributesBundle",
        "attribute".into(),
        "doctrine_mongodb.odm.default_attribute_metadata_driver",
    );
}

#[test]
fn testDocumentManagerMetadataCacheDriverConfiguration() {
    let Some(container) = compiled("mongodb_service_multiple_connections") else {
        return;
    };

    for (id, class) in [
        (
            "doctrine_mongodb.odm.dm1_metadata_cache",
            "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter",
        ),
        (
            "doctrine_mongodb.odm.dm2_metadata_cache",
            "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter",
        ),
    ] {
        let definition = container.get_definition(id).unwrap();
        assert_eq!(definition.class().as_deref(), Some(class));
    }
}

#[test]
fn testDocumentManagerMemcachedMetadataCacheDriverConfiguration() {
    let Some(container) = compiled("mongodb_service_simple_single_connection") else {
        return;
    };

    let definition = container
        .get_definition("doctrine_mongodb.odm.default_metadata_cache")
        .unwrap();
    assert_eq!(
        definition.class().as_deref(),
        Some("Symfony\\Component\\Cache\\Adapter\\MemcachedAdapter")
    );
    let argument = definition.argument(0).unwrap();
    assert_eq!(
        Reference::from_value(&argument).unwrap().id(),
        "doctrine_mongodb.odm.default_memcached_instance"
    );

    let definition = container
        .get_definition("doctrine_mongodb.odm.default_memcached_instance")
        .unwrap();
    assert_eq!(definition.class().as_deref(), Some("Memcached"));

    let calls = method_calls(&definition);
    assert_equals("addServer", at(&calls[0], 0), "");
    let arguments = arr(&at(&calls[0], 1));
    assert_equals("localhost", at(&arguments, 0), "");
    assert_equals(11211, at(&arguments, 1), "");
}

#[test]
fn testDependencyInjectionImportsOverrideDefaults() {
    let Some(mut container) = get_container("XmlBundle") else {
        return;
    };
    let loader = DoctrineMongoDBExtension::new();
    let alias = loader.get_alias();
    container.register_extension(Arc::new(loader));
    container.prepend_extension_config(&alias, build_configuration(&php_array![]));

    let mut container = load_from_file(container, "odm_imports");
    compile(&mut container);

    // assertSame(self::useNativeLazyObject(), ! $container->getParameter(…))
    let parameter = container
        .get_parameter("doctrine_mongodb.odm.auto_generate_proxy_classes")
        .unwrap();
    assert!(!parameter.is_truthy());
}

#[test]
fn testResolveTargetDocument() {
    let Some(container) = compiled("odm_resolve_target_document") else {
        return;
    };

    let definition = container
        .get_definition("doctrine_mongodb.odm.listeners.resolve_target_document")
        .unwrap();
    assert_definition_method_call_once(
        &definition,
        "addResolveTargetDocument",
        &php_array![
            "Symfony\\Component\\Security\\Core\\User\\UserInterface",
            "MyUserClass",
            php_array![]
        ],
    );

    // The pinned ODM's ResolveTargetDocumentListener is an EventSubscriber.
    assert_equals(
        php_array![php_array![]],
        definition.tag("doctrine_mongodb.odm.event_subscriber"),
        "",
    );
}

#[test]
fn testFilters() {
    let Some(container) = compiled("odm_filters") else {
        return;
    };

    let complex_parameters = php_array![
        "integer" => 1,
        "string" => "foo",
        "object" => php_array!["key" => "value"],
        "array" => php_array![1, 2, 3],
    ];

    let definition = container
        .get_definition("doctrine_mongodb.odm.default_configuration")
        .unwrap();
    for (name, class, parameters) in [
        ("disabled_filter", "DisabledFilter", php_array![]),
        ("basic_filter", "BasicFilter", php_array![]),
        ("complex_filter", "ComplexFilter", complex_parameters),
    ] {
        assert_definition_method_call_any(
            &definition,
            "addFilter",
            &php_array![name, format!("{FILTERS}\\{class}"), parameters],
        );
    }

    let definition = container
        .get_definition("doctrine_mongodb.odm.default_manager_configurator")
        .unwrap();
    assert_equals(
        php_array!["basic_filter", "complex_filter"],
        definition.argument(0).unwrap(),
        "Only enabled filters are passed to the ManagerConfigurator.",
    );
}

#[test]
fn testCustomTypes() {
    let Some(container) = compiled("odm_types") else {
        return;
    };

    let expected = php_array![
        "custom_type_shortcut" => php_array!["class" => "Vendor\\Type\\CustomTypeShortcut"],
        "custom_type" => php_array!["class" => "Vendor\\Type\\CustomType"],
    ];

    let definition = container
        .get_definition("doctrine_mongodb.odm.manager_configurator.abstract")
        .unwrap();
    assert_definition_method_call_any(&definition, "loadTypes", &php_array![expected]);
}

/// The arguments of the definition's calls to the method.
fn calls_to(definition: &Definition, method_name: &str) -> Vec<Value> {
    method_calls(definition)
        .into_iter()
        .filter(|call| at(call, 0).identical(&Value::from(method_name)))
        .map(|call| at(&call, 1))
        .collect()
}

/// `assertDefinitionMethodCallAny($definition, $methodName, $params)`.
#[track_caller]
fn assert_definition_method_call_any(
    definition: &Definition,
    method_name: &str,
    params: &PhpArray,
) {
    let calls = calls_to(definition, method_name);
    assert!(
        !calls.is_empty(),
        "Method '{method_name}' is expected to be called, but it was never called."
    );
    let params = Value::from(params.clone());
    assert!(
        calls.iter().any(|call| params.identical(call)),
        "Expected parameters to method '{method_name}' did not match the actual parameters.\nexpected: {params:?}\nactual:   {calls:?}"
    );
}

/// `assertDefinitionMethodCallOnce($definition, $methodName, $params)`.
#[track_caller]
fn assert_definition_method_call_once(
    definition: &Definition,
    method_name: &str,
    params: &PhpArray,
) {
    let calls = calls_to(definition, method_name);
    assert_eq!(
        calls.len(),
        1,
        "Method '{method_name}' is expected to be called only once."
    );
    assert_equals(
        params.clone(),
        calls[0].clone(),
        &format!(
            "Expected parameters to method '{method_name}' did not match the actual parameters."
        ),
    );
}
