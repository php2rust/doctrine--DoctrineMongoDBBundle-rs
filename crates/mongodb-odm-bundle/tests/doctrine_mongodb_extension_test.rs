//! `DoctrineMongoDBExtensionTest`. Not ported: the tests of what the ODM
//! port has not (the encryption commands, the `autoEncryption` setters of
//! its configuration, the lazy ghost objects of
//! `testRegistryGetManagerForClass`), and the two tests that skip in PHP on
//! the pinned ODM (`testTransactionalFlushConfigurationWhenNotSupported`,
//! `testAutoEncryptionMinimumODMVersion`).
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DependencyInjection/DoctrineMongoDBExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares extensions (Arc)"
)]

use std::sync::{Arc, Once};

use doctrine_mongodb_bundle::argument_resolver::map_document;
use doctrine_mongodb_bundle::dependency_injection::DoctrineMongoDBExtension;
use doctrine_mongodb_bundle::dependency_injection::compiler::{
    CreateProxyDirectoryPass, ServiceRepositoryCompilerPass,
};
use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rust_doctrine_mongodb_odm::mapping::attributes::{
    ClassAttributes, Document, Field, Id, register_attributes,
};
use php2rust_doctrine_mongodb_odm::object::declare_class;
use php2rust_doctrine_persistence::php_reflection::{ClassInfo, PropertyInfo};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{AttributeMetadata, ClassMetadata, Reflector};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, ResolveParameterPlaceHoldersPass,
};
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{
    Alias, ContainerBuilder, ContainerInterface as _, Definition, InvalidBehavior,
};
use symfony_doctrine_bridge::attribute::map_entity::MapEntity;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;

use crate::di_support::{
    FIXTURES, TEST_ATTRIBUTE_LISTENER, arr, assert_equals, assert_same, at, bundles, container,
    dir, equals, method_calls, reference, share,
};

/// `buildConfiguration($settings)`.
pub fn build_configuration(settings: &PhpArray) -> PhpArray {
    let mut config = php_array![
        "connections" => php_array!["default" => php_array![]],
        "document_managers" => php_array!["default" => php_array![]],
    ];
    for (key, value) in settings.iter() {
        config.insert(key.clone(), value.clone());
    }
    config
}

/// `buildMinimalContainer()`.
fn build_minimal_container() -> ContainerBuilder {
    container(&php_array![
        "kernel.root_dir" => "/tmp",
        "kernel.project_dir" => "/tmp",
        "kernel.cache_dir" => "/tmp/doctrine_mongodb_odm_bundle",
        "kernel.name" => "kernel",
        "kernel.environment" => "test",
        "kernel.debug" => "true",
        "kernel.bundles" => php_array![],
        "kernel.bundles_metadata" => php_array![],
        "kernel.container_class" => "Symfony\\Component\\DependencyInjection\\Container",
    ])
}

/// `getContainer($bundles)`.
fn get_container(names: &[&str]) -> ContainerBuilder {
    let (map, metadata_map) = bundles(names);
    container(&php_array![
        "kernel.debug" => false,
        "kernel.bundles" => map,
        "kernel.bundles_metadata" => metadata_map,
        "kernel.cache_dir" => "/tmp",
        "kernel.environment" => "test",
        "kernel.name" => "kernel",
        "kernel.root_dir" => "/tmp",
        "kernel.project_dir" => "/tmp",
        "kernel.container_class" => "Symfony\\Component\\DependencyInjection\\Container",
    ])
}

/// `(new DoctrineMongoDBExtension())->load([$config], $container)`.
fn load(config: PhpArray, container: &mut ContainerBuilder) {
    DoctrineMongoDBExtension::new()
        .load(&[config], container)
        .unwrap();
}

#[rstest]
#[case("proxy_namespace", "proxy_namespace", "foo")]
#[case("proxy-namespace", "proxy_namespace", "bar")]
fn testParameterOverride(#[case] option: &str, #[case] parameter: &str, #[case] value: &str) {
    let mut container = build_minimal_container();
    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();
    load(
        build_configuration(&php_array! { option => value }),
        &mut container,
    );

    assert_equals(
        value,
        container
            .get_parameter(&format!("doctrine_mongodb.odm.{parameter}"))
            .unwrap(),
        "",
    );
}

#[test]
fn testAsDocumentListenerAttribute() {
    if dir().is_none() {
        return;
    }
    let mut container = get_container(&["DocumentListenerBundle"]);
    container.register_extension(Arc::new(DoctrineMongoDBExtension::new()));
    load(
        php_array![
            "connections" => php_array!["default" => php_array![]],
            "document_managers" => php_array![
                "default" => php_array![
                    "mappings" => php_array!["DocumentListenerBundle" => "attribute"],
                ],
            ],
        ],
        &mut container,
    );

    container
        .register(TEST_ATTRIBUTE_LISTENER, Some(TEST_ATTRIBUTE_LISTENER))
        .unwrap()
        .set_autowired(true)
        .set_autoconfigured(true)
        .set_public(false);
    let alias = format!("test_alias__{TEST_ATTRIBUTE_LISTENER}");
    container
        .set_alias(&alias, Alias::new(TEST_ATTRIBUTE_LISTENER, true))
        .unwrap();
    container.compile(false).unwrap();

    let listener_definition = container.get_definition(&alias).unwrap();

    assert_same(
        php_array![php_array![
            "event" => "prePersist",
            "connection" => "test",
            "priority" => 10,
        ]],
        listener_definition.tag("doctrine_mongodb.odm.event_listener"),
        "",
    );
}

#[rstest]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\Document")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\EmbeddedDocument")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\MappedSuperclass")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\View")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\QueryResultDocument")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\File")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\Document")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\EmbeddedDocument")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\MappedSuperclass")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\View")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\QueryResultDocument")]
#[case("Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\File")]
fn testDocumentAttributeExcludesFromContainer(#[case] class: &str) {
    if dir().is_none() {
        return;
    }
    let mut container = get_container(&["OtherXmlBundle"]);
    load(build_configuration(&php_array![]), &mut container);

    let autoconfigurator = container
        .get_attribute_autoconfigurators()
        .get(class)
        .and_then(|configurators| configurators.first().cloned())
        .unwrap_or_else(|| panic!("no attribute autoconfigurator for {class}"));

    let definition = Definition::child("");
    let attribute = AttributeMetadata {
        class: class.to_owned(),
        arguments: PhpArray::new(),
    };
    // Any class: the configurator does not look at the reflector.
    let reflected = container
        .class_registry()
        .class(TEST_ATTRIBUTE_LISTENER)
        .unwrap();
    autoconfigurator(&definition, &attribute, &Reflector::Class(reflected)).unwrap();

    assert_same(
        php_array![php_array!["source" => format!("with #[{class}] attribute")]],
        definition.tag("container.excluded"),
        "",
    );
}

#[rstest]
#[case::mappings(php_array![
    "dm1" => php_array!["connection" => "cn1", "mappings" => php_array!["OtherXmlBundle" => Value::Null]],
    "dm2" => php_array!["connection" => "cn2", "mappings" => php_array!["XmlBundle" => Value::Null]],
    "dm3" => php_array!["connection" => "cn3", "mappings" => php_array!["NewXmlBundle" => Value::Null]],
])]
#[case::auto_mapping(php_array![
    "dm1" => php_array!["connection" => "cn1", "auto_mapping" => true],
    "dm2" => php_array!["connection" => "cn2", "mappings" => php_array!["XmlBundle" => Value::Null]],
    "dm3" => php_array!["connection" => "cn2", "mappings" => php_array!["NewXmlBundle" => Value::Null]],
])]
#[case::auto_mapping_and_mappings(php_array![
    "dm1" => php_array![
        "connection" => "cn1",
        "auto_mapping" => true,
        "mappings" => php_array!["OtherXmlBundle" => Value::Null],
    ],
    "dm2" => php_array!["connection" => "cn2", "mappings" => php_array!["XmlBundle" => Value::Null]],
    "dm3" => php_array!["connection" => "cn2", "mappings" => php_array!["NewXmlBundle" => Value::Null]],
])]
fn testAutomapping(#[case] document_managers: PhpArray) {
    let Some(dir) = dir() else { return };
    let mut container = get_container(&["OtherXmlBundle", "XmlBundle", "NewXmlBundle"]);

    load(
        php_array![
            "default_database" => "test_database",
            "connections" => php_array![
                "cn1" => php_array![],
                "cn2" => php_array![],
                "cn3" => php_array![],
            ],
            "document_managers" => document_managers,
        ],
        &mut container,
    );

    for (manager, bundle, config) in [
        ("dm1", "OtherXmlBundle", "Resources/config/doctrine"),
        ("dm2", "XmlBundle", "Resources/config/doctrine"),
        ("dm3", "NewXmlBundle", "config/doctrine"),
    ] {
        let directory = format!("{dir}/Fixtures/Bundles/{bundle}/{config}");
        let expected = php_array! {
            directory => format!("{FIXTURES}\\Bundles\\{bundle}\\Document")
        };
        let driver = container
            .get_definition(&format!(
                "doctrine_mongodb.odm.{manager}_xml_metadata_driver"
            ))
            .unwrap();
        assert_same(expected, at(&driver.arguments(), 0), manager);
    }
}

/// `assertDICDefinitionMethodCall($definition, $methodName, $params)`.
#[track_caller]
fn assert_dic_definition_method_call(definition: &Definition, method_name: &str, params: PhpArray) {
    let call = method_calls(definition)
        .into_iter()
        .find(|call| at(call, 0).identical(&Value::from(method_name)))
        .unwrap_or_else(|| {
            panic!(
                "Method '{method_name}' is expected to be called once, definition does not contain a call though."
            )
        });
    assert_equals(params, at(&call, 1), method_name);
}

#[test]
fn testFactoriesAreRegistered() {
    if dir().is_none() {
        return;
    }
    let mut container = get_container(&["OtherXmlBundle"]);
    load(
        php_array![
            "default_database" => "test_database",
            "connections" => php_array!["cn1" => php_array![], "cn2" => php_array![]],
            "document_managers" => php_array![
                "dm1" => php_array![
                    "connection" => "cn1",
                    "repository_factory" => "repository_factory_service",
                    "persistent_collection_factory" => "persistent_collection_factory_service",
                ],
            ],
        ],
        &mut container,
    );

    let config_dm1 = container
        .get_definition("doctrine_mongodb.odm.dm1_configuration")
        .unwrap();

    assert_dic_definition_method_call(
        &config_dm1,
        "setRepositoryFactory",
        php_array![reference("repository_factory_service")],
    );
    assert_dic_definition_method_call(
        &config_dm1,
        "setPersistentCollectionFactory",
        php_array![reference("persistent_collection_factory_service")],
    );
}

#[test]
fn testPublicServicesAndAliases() {
    let mut container = build_minimal_container();
    load(build_configuration(&php_array![]), &mut container);

    for id in [
        "doctrine_mongodb",
        "doctrine_mongodb.odm.default_document_manager",
    ] {
        assert!(container.get_definition(id).unwrap().is_public(), "{id}");
    }
    assert!(
        container
            .get_alias("doctrine_mongodb.odm.document_manager")
            .unwrap()
            .is_public()
    );
}

#[test]
fn testMessengerIntegration() {
    let mut container = build_minimal_container();
    // symfony/messenger is not among the recorded packages.
    let mut classes = (*container.class_registry()).clone();
    classes.add_class(ClassMetadata::interface(
        "Symfony\\Component\\Messenger\\MessageBusInterface",
    ));
    classes.add_class(ClassMetadata::class(
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineClearEntityManagerWorkerSubscriber",
    ));
    container.set_class_registry(Arc::new(classes));
    load(build_configuration(&php_array![]), &mut container);

    let subscriber = container
        .get_definition(
            "doctrine_mongodb.messenger.event_subscriber.doctrine_clear_document_manager",
        )
        .unwrap();
    assert_eq!(subscriber.arguments().len(), 1);
}

#[test]
fn testControllerResolver() {
    if dir().is_none() {
        return;
    }
    let mut container = get_container(&["OtherXmlBundle"]);
    load(build_configuration(&php_array![]), &mut container);

    let controller_resolver = container
        .get_definition("doctrine_mongodb.odm.entity_value_resolver")
        .unwrap();

    assert_equals(
        php_array![
            reference("doctrine_mongodb"),
            Value::from(Reference::with_behavior(
                "doctrine_mongodb.odm.document_value_resolver.expression_language",
                InvalidBehavior::Ignore,
            )),
        ],
        controller_resolver.arguments(),
        "",
    );

    let mut container = get_container(&["OtherXmlBundle"]);
    load(
        build_configuration(&php_array![
            "controller_resolver" => php_array!["enabled" => false, "auto_mapping" => false],
        ]),
        &mut container,
    );

    let defaults = container
        .get_definition("doctrine_mongodb.odm.entity_value_resolver")
        .unwrap()
        .argument(2)
        .unwrap();
    let defaults = Definition::from_value(&defaults).expect("a Definition");
    defaults.set_public(true);
    container
        .set_definition("controller_resolver_defaults", defaults)
        .unwrap();
    container.compile(false).unwrap();
    let defaults = container
        .get("controller_resolver_defaults", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let expected = map_document(&php_array![
        Value::Null,
        Value::Null,
        Value::Null,
        php_array![],
        Value::Null,
        Value::Null,
        Value::Null,
        true
    ])
    .unwrap();
    assert_eq!(Some(&expected), MapEntity::of(&defaults));
}

/// `assertContains(['setUseTransactionalFlush', [$value]],
/// $configuration->getMethodCalls())` for the default manager with these
/// options.
fn assert_transactional_flush(document_manager: PhpArray, value: bool) {
    let mut container = build_minimal_container();
    container
        .set_parameter("kernel.debug", Value::Bool(false))
        .unwrap();
    load(
        build_configuration(&php_array![
            "document_managers" => php_array!["default" => document_manager],
        ]),
        &mut container,
    );

    let expected = Value::from(php_array!["setUseTransactionalFlush", php_array![value]]);
    assert!(
        container
            .get_definition("doctrine_mongodb.odm.default_configuration")
            .unwrap()
            .method_calls()
            .values()
            .any(|call| equals(&expected, call))
    );
}

#[test]
fn testDefaultTransactionalFlush() {
    assert_transactional_flush(php_array![], false);
}

#[test]
fn testUseTransactionalFlush() {
    assert_transactional_flush(php_array!["use_transactional_flush" => true], true);
}

#[test]
fn testAutoEncryptionWithEmptyKmsProvider() {
    let mut container = build_minimal_container();
    load(
        php_array![
            "connections" => php_array![
                "default" => php_array![
                    "autoEncryption" => php_array![
                        "keyVaultNamespace" => "db.vault",
                        "kmsProvider" => php_array!["type" => "aws"],
                    ],
                ],
            ],
            "document_managers" => php_array!["default" => php_array![]],
        ],
        &mut container,
    );
    ServiceRepositoryCompilerPass
        .process(&mut container)
        .unwrap();

    let client_def = container
        .get_definition("doctrine_mongodb.odm.default_connection")
        .unwrap();
    let driver_options = arr(&client_def.argument(2).unwrap());

    assert_equals(
        php_array!["aws" => Value::from(Definition::new(Some("stdClass"), PhpArray::new()))],
        at(&arr(&at(&driver_options, "autoEncryption")), "kmsProviders"),
        "",
    );
}

/// `Fixtures\\Bundles\\AttributesBundle\\Document\\TestDocument`.
fn declare_test_document() -> String {
    static ONCE: Once = Once::new();
    let class = format!("{FIXTURES}\\Bundles\\AttributesBundle\\Document\\TestDocument");
    ONCE.call_once(|| {
        let file = format!(
            "{}/Fixtures/Bundles/AttributesBundle/Document/TestDocument.php",
            dir().expect("upstream/")
        );
        declare_class(
            ClassInfo::class(&class)
                .file(file)
                .property(PropertyInfo::typed("id", "string", true).default_value(Value::Null))
                .property(PropertyInfo::typed("name", "string", true).default_value(Value::Null)),
        );
        register_attributes(
            ClassAttributes::new(&class)
                .class(Document::default())
                .property("id", [Id::default().into()])
                .property("name", [Field::typed("string").into()]),
        );
    });
    class
}

// "Symfony Lazy Objects" needs the LazyGhostTrait, which Symfony 8 removed.
#[rstest]
#[case::proxy_manager(php_array![
    "enable_lazy_ghost_objects" => false,
    "enable_native_lazy_objects" => false,
])]
#[case::native_lazy_objects(php_array!["enable_native_lazy_objects" => true])]
fn testRegistryGetManagerForClass(#[case] mut config: PhpArray) {
    if dir().is_none() {
        return;
    }
    let test_document = declare_test_document();
    let mut container = get_container(&["AttributesBundle"]);
    config.insert(
        "connections",
        Value::from(php_array!["default" => php_array![]]),
    );
    config.insert(
        "document_managers",
        Value::from(php_array!["default" => php_array![
            "mappings" => php_array!["AttributesBundle" => php_array!["type" => "attribute"]],
        ]]),
    );
    load(build_configuration(&config), &mut container);
    ResolveParameterPlaceHoldersPass::default()
        .process(&mut container)
        .unwrap();
    ServiceRepositoryCompilerPass
        .process(&mut container)
        .unwrap();
    CreateProxyDirectoryPass.process(&mut container).unwrap();

    container.compile(false).unwrap();
    let container = share(container);
    let get = |id: &str| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    };
    let registry = ManagerRegistryObject::of(&get("doctrine_mongodb")).expect("a ManagerRegistry");
    let manager = ObjectManagerObject::manager_of(&get("doctrine_mongodb.odm.document_manager"))
        .expect("an object manager");
    let dm = document_manager_of(manager).expect("a DocumentManager");

    // Create a lazy object
    let reference = dm
        .get_reference(&test_document, &Value::from("some"))
        .unwrap();
    assert_eq!(test_document, reference.class());
    let found = registry
        .get_manager_for_class(reference.class())
        .unwrap()
        .and_then(document_manager_of)
        .expect("The manager is found for the proxy document class");
    assert!(Arc::ptr_eq(&dm, &found));
}
