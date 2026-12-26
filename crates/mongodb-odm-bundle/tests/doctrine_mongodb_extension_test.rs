//! `DoctrineMongoDBExtensionTest`. Not ported: the lazy ghost objects of
//! `testRegistryGetManagerForClass`, and the two tests that skip in PHP on
//! the pinned ODM (`testTransactionalFlushConfigurationWhenNotSupported`,
//! `testAutoEncryptionMinimumODMVersion`).
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DependencyInjection/DoctrineMongoDBExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares extensions (Arc)"
)]

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_mongodb_odm::mapping::attributes::{
    ClassAttributes, Document, Field, Id, register_attributes,
};
use php2rs_doctrine_mongodb_odm::object::declare_class;
use php2rs_doctrine_mongodb_odm_bundle::argument_resolver::map_document;
use php2rs_doctrine_mongodb_odm_bundle::command::encryption::{
    DiagnosticCommand, DumpFieldsMapCommand,
};
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::DoctrineMongoDBExtension;
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::compiler::{
    CreateProxyDirectoryPass, ServiceRepositoryCompilerPass,
};
use php2rs_doctrine_mongodb_odm_bundle::services::{
    ClientObject, ConfigurationObject, DocumentManagerObject,
};
use php2rs_doctrine_persistence::php_reflection::{ClassInfo, PropertyInfo};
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
    let dm = DocumentManagerObject::of(&get("doctrine_mongodb.odm.document_manager"))
        .expect("a DocumentManager");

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

/// `$array[$key]`, an array.
fn array_at(array: &PhpArray, key: &str) -> PhpArray {
    arr(&at(array, key))
}

/// What the `autoEncryption` tests look at: the driver options of the
/// client's definition, and the ODM configuration.
struct AutoEncryption {
    driver_options: PhpArray,
    default_kms_provider: Option<String>,
    default_master_key: Option<PhpArray>,
    odm_driver_options: PhpArray,
}

impl AutoEncryption {
    /// `$loader->load([$config], $container)` with this `autoEncryption`
    /// of the default connection.
    fn load(mut container: ContainerBuilder, auto_encryption: PhpArray) -> Self {
        load_auto_encryption(&mut container, auto_encryption);

        let driver_options = container
            .get_definition("doctrine_mongodb.odm.default_connection")
            .unwrap()
            .argument(2)
            .unwrap();
        let container = share(container);
        let configuration = container
            .get(
                "doctrine_mongodb.odm.default_configuration",
                InvalidBehavior::Exception,
            )
            .unwrap()
            .unwrap();
        let configuration = ConfigurationObject::of(&configuration).expect("a Configuration");
        let configuration = configuration.lock().unwrap();
        Self {
            driver_options: arr(&driver_options),
            default_kms_provider: configuration.get_default_kms_provider(),
            default_master_key: configuration.get_default_master_key().unwrap(),
            odm_driver_options: configuration.get_driver_options(),
        }
    }

    /// `$driverOptions['autoEncryption']`.
    fn client(&self) -> PhpArray {
        array_at(&self.driver_options, "autoEncryption")
    }

    /// `$odmConfiguration->getDriverOptions()['autoEncryption']`.
    fn odm(&self) -> PhpArray {
        array_at(&self.odm_driver_options, "autoEncryption")
    }
}

/// `$loader->load([$config], $container)` with this `autoEncryption` of
/// the default connection, and `ServiceRepositoryCompilerPass`.
fn load_auto_encryption(container: &mut ContainerBuilder, auto_encryption: PhpArray) {
    load(
        php_array![
            "connections" => php_array![
                "default" => php_array!["autoEncryption" => auto_encryption],
            ],
            "document_managers" => php_array!["default" => php_array![]],
        ],
        container,
    );
    ServiceRepositoryCompilerPass.process(container).unwrap();
}

#[test]
fn testEncryptionCommands() {
    let mut container = build_minimal_container();
    load_auto_encryption(
        &mut container,
        php_array![
            "kmsProvider" => php_array!["type" => "local", "key" => "base64_encoded_key"],
        ],
    );
    let container = share(container);

    for (id, class) in [
        (
            "doctrine_mongodb.odm.command.encryption_dump_fields_map",
            DumpFieldsMapCommand::CLASS,
        ),
        (
            "doctrine_mongodb.odm.command.encryption_diagnostic",
            DiagnosticCommand::CLASS,
        ),
    ] {
        let command = container.get(id, InvalidBehavior::Exception).unwrap();
        let command = command.unwrap();
        assert_eq!(class, command.as_object().unwrap().class());
    }
}

#[test]
fn testAutoEncryptionWithKeyVaultClientService() {
    let mut container = build_minimal_container();

    // Define a dummy service for the keyVaultClient
    let dummy_service_id = "my_key_vault_client_service";
    container
        .register(dummy_service_id, Some("MongoDB\\Client"))
        .unwrap();

    let loaded = AutoEncryption::load(
        container,
        php_array![
            "keyVaultNamespace" => "db.vault",
            "keyVaultClient" => dummy_service_id,
            "kmsProvider" => php_array!["type" => "local", "key" => "base64_encoded_key"],
        ],
    );

    let mut client = loaded.client();
    let key_vault_client = at(&client, "keyVaultClient");
    assert!(Reference::from_value(&key_vault_client).is_some());
    assert_equals(dummy_service_id, key_vault_client, "");
    assert_equals("db.vault", at(&client, "keyVaultNamespace"), "");
    assert_equals(
        php_array!["local" => php_array!["key" => "base64_encoded_key"]],
        at(&client, "kmsProviders"),
        "",
    );

    // Auto encryption configuration should be set in the ODM configuration
    assert_eq!(Some("local"), loaded.default_kms_provider.as_deref());
    assert_eq!(None, loaded.default_master_key);
    let mut odm = loaded.odm();
    assert!(ClientObject::of(&at(&odm, "keyVaultClient")).is_some());

    // Ensure the driver option set in the client matches the ODM configuration
    // except for the keyVaultClient, which is a service reference
    client.remove(&"keyVaultClient".into());
    odm.remove(&"keyVaultClient".into());
    assert_equals(client, odm, "");
}

#[test]
fn testAutoEncryptionWithComplexKmsAndSchemaMap() {
    let schema_map = php_array![
        "db.coll.users" => php_array![
            "bsonType" => "object",
            "encryptMetadata" => php_array!["keyId" => "/dataKeyId"],
            "properties" => php_array!["ssn" => php_array!["encrypt" => php_array![
                "bsonType" => "string",
                "algorithm" => "AEAD_AES_256_CBC_HMAC_SHA_512-Deterministic",
            ]]],
        ],
    ];
    let master_key = php_array![
        "region" => "eu-west-3",
        "key" => "arn:aws:kms:eu-west-3:123456789012:key/abcd1234-a123-456a-a12b-a123b4cd56ef",
    ];
    let loaded = AutoEncryption::load(
        build_minimal_container(),
        php_array![
            "keyVaultNamespace" => "db.vault",
            "kmsProvider" => php_array![
                "type" => "aws",
                "accessKeyId" => "test",
                "secretAccessKey" => "secret",
            ],
            "schemaMap" => schema_map.clone(),
            "masterKey" => master_key.clone(),
        ],
    );

    let client = loaded.client();
    assert_equals(
        php_array!["aws" => php_array!["accessKeyId" => "test", "secretAccessKey" => "secret"]],
        at(&client, "kmsProviders"),
        "",
    );
    assert_equals(schema_map, at(&client, "schemaMap"), "");
    assert_equals("db.vault", at(&client, "keyVaultNamespace"), "");

    // Auto encryption configuration should be set in the ODM configuration
    assert_eq!(Some("aws"), loaded.default_kms_provider.as_deref());
    assert_same(master_key, loaded.default_master_key.clone().unwrap(), "");

    // Ensure the driver option set in the client matches the ODM configuration
    assert_equals(client, loaded.odm(), "");
}

#[test]
fn testAutoEncryptionWithExtraOptions() {
    let loaded = AutoEncryption::load(
        build_minimal_container(),
        php_array![
            "keyVaultNamespace" => "db.vault",
            "kmsProvider" => php_array!["type" => "local", "key" => "base64_encoded_key"],
            "extraOptions" => php_array![
                "cryptSharedLibPath" => "/another/path.so",
                "cryptSharedLibRequired" => false,
                "mongocryptdSpawnPath" => "/custom/mongocryptd",
            ],
        ],
    );

    let client = loaded.client();
    let extra_options = array_at(&client, "extraOptions");
    assert_equals(
        "/another/path.so",
        at(&extra_options, "cryptSharedLibPath"),
        "",
    );
    assert_same(false, at(&extra_options, "cryptSharedLibRequired"), "");
    assert_equals(
        "/custom/mongocryptd",
        at(&extra_options, "mongocryptdSpawnPath"),
        "",
    );

    let driver_options = &loaded.driver_options;
    assert!(driver_options.get(&"typeMap".into()).is_some()); // Default option
    // Added by normalizeDriverOptions
    let driver = array_at(driver_options, "driver");
    assert_equals("symfony-mongodb", at(&driver, "name"), "");
    assert!(driver.get(&"version".into()).is_some());

    // Auto encryption configuration should be set in the ODM configuration
    assert_eq!(Some("local"), loaded.default_kms_provider.as_deref());
    assert_eq!(None, loaded.default_master_key);

    // Ensure the driver option set in the client matches the ODM configuration
    assert_equals(client, loaded.odm(), "");
}
