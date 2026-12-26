//! `ConfigurationTest`: the `doctrine_mongodb` tree on upstream's
//! configurations (`Fixtures/config/yml/full.yml` and `xml/full.xml` are
//! read from `upstream/`; that test skips when it is not fetched).
//!
//! `useLazyGhostObject()` and `useNativeLazyObject()` are true on the
//! pinned PHP 8.4 and doctrine/mongodb-odm 2.17.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DependencyInjection/ConfigurationTest.php

use std::fs;
use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm::configuration::{
    AUTOGENERATE_EVAL, AUTOGENERATE_FILE_NOT_EXISTS, AUTOGENERATE_NEVER,
};
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::configuration::Configuration;
use rstest::rstest;
use symfony_config::util::XmlUtils;
use symfony_config::{Error, Processor};
use symfony_yaml::Flags;

use crate::di_support::{arr, assert_equals, at, dir, installed};

/// `$processor->processConfiguration(new Configuration(), $configs)`.
fn process(configs: &PhpArray) -> Result<PhpArray, Error> {
    installed();
    Processor::new().process_configuration(&Configuration::new(), configs)
}

/// `foreach ($expected as $key => $value) assertEquals($value, $options[$key])`.
fn assert_options(expected: &PhpArray, options: &PhpArray) {
    for (key, value) in expected.iter() {
        assert_equals(value.clone(), at(options, key.clone()), &format!("{key:?}"));
    }
}

#[test]
fn testDefaults() {
    let options = process(&PhpArray::new()).unwrap();

    let defaults = php_array![
        "auto_generate_hydrator_classes" => false,
        "auto_generate_proxy_classes" => AUTOGENERATE_EVAL,
        "auto_generate_persistent_collection_classes" => AUTOGENERATE_NEVER,
        "enable_lazy_ghost_objects" => true,
        "enable_native_lazy_objects" => true,
        "default_database" => "default",
        "document_managers" => php_array![],
        "connections" => php_array![],
        "proxy_dir" => "%kernel.cache_dir%/doctrine/odm/mongodb/Proxies",
        "resolve_target_documents" => php_array![],
        "proxy_namespace" => "MongoDBODMProxies",
        "hydrator_dir" => "%kernel.cache_dir%/doctrine/odm/mongodb/Hydrators",
        "hydrator_namespace" => "Hydrators",
        "default_commit_options" => php_array![],
        "persistent_collection_dir" => "%kernel.cache_dir%/doctrine/odm/mongodb/PersistentCollections",
        "persistent_collection_namespace" => "PersistentCollections",
        "types" => php_array![],
        "controller_resolver" => php_array!["enabled" => true, "auto_mapping" => true],
    ];

    assert_equals(defaults, options, "");
}

/// `provideFullConfiguration()`: the `doctrine_mongodb` configuration of
/// `Fixtures/config/$format/full.$format`.
fn full_configuration(dir: &str, format: &str) -> Value {
    let file = format!("{dir}/Fixtures/config/{format}/full.{format}");
    if format == "xml" {
        let xml = XmlUtils::load_file(Path::new(&file), None).unwrap();
        let config = xml
            .get_elements_by_tag_name(xml.root(), "config")
            .first()
            .copied()
            .expect("a config element");
        return XmlUtils::convert_dom_element_to_array(&xml, config, true).unwrap();
    }
    let yaml = symfony_yaml::parse(&fs::read(&file).unwrap(), Flags::NONE).unwrap();
    at(&arr(&yaml), "doctrine_mongodb")
}

#[rstest]
#[case::yaml("yml")]
#[case::xml("xml")]
fn testFullConfiguration(#[case] format: &str) {
    let Some(dir) = dir() else { return };
    let config = full_configuration(dir, format);

    let (options, deprecations) =
        symfony_deprecation_contracts::collect(|| process(&PhpArray::list([config])));
    let options = options.unwrap();
    let deprecations: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    // expectDeprecation(): the message is among the triggered ones (the
    // fixture also sets the two deprecated lazy object options).
    let expected = "Since doctrine/mongodb-odm-bundle 5.4: The \"context\" driver option is deprecated and will be removed in 3.0. This option is ignored by the MongoDB driver version 2.";
    assert!(
        deprecations.iter().any(|message| message == expected),
        "{deprecations:?}"
    );

    let expected = php_array![
        "auto_generate_hydrator_classes" => 1,
        "auto_generate_proxy_classes" => AUTOGENERATE_FILE_NOT_EXISTS,
        "auto_generate_persistent_collection_classes" => AUTOGENERATE_EVAL,
        "enable_native_lazy_objects" => false,
        "enable_lazy_ghost_objects" => false,
        "default_connection" => "conn1",
        "default_database" => "default_db_name",
        "default_document_manager" => "default_dm_name",
        "hydrator_dir" => "%kernel.cache_dir%/doctrine/odm/mongodb/Test_Hydrators",
        "hydrator_namespace" => "Test_Hydrators",
        "proxy_dir" => "%kernel.cache_dir%/doctrine/odm/mongodb/Test_Proxies",
        "proxy_namespace" => "Test_Proxies",
        "persistent_collection_dir" => "%kernel.cache_dir%/doctrine/odm/mongodb/Test_Pcolls",
        "persistent_collection_namespace" => "Test_Pcolls",
        "default_commit_options" => php_array![
            "j" => false,
            "timeout" => 10,
            "w" => "majority",
            "wtimeout" => 10,
        ],
        "connections" => php_array![
            "conn1" => php_array![
                "server" => "mongodb://localhost",
                "options" => php_array![
                    "connectTimeoutMS" => 500,
                    "db" => "database_val",
                    "journal" => true,
                    "password" => "password_val",
                    "readPreference" => "secondaryPreferred",
                    "readPreferenceTags" => php_array![
                        php_array!["dc" => "east", "use" => "reporting"],
                        php_array!["dc" => "west"],
                        php_array![],
                    ],
                    "replicaSet" => "foo",
                    "socketTimeoutMS" => 1000,
                    "ssl" => true,
                    "tls" => true,
                    "tlsAllowInvalidCertificates" => false,
                    "tlsAllowInvalidHostnames" => false,
                    "tlsCAFile" => "/path/to/cert.pem",
                    "tlsCertificateKeyFile" => "/path/to/key.crt",
                    "tlsCertificateKeyFilePassword" => "secret",
                    "tlsDisableCertificateRevocationCheck" => false,
                    "tlsDisableOCSPEndpointCheck" => false,
                    "tlsInsecure" => false,
                    "authMechanism" => "MONGODB-X509",
                    "authSource" => "some_db",
                    "username" => "username_val",
                    "retryReads" => false,
                    "retryWrites" => false,
                    "w" => "majority",
                    "wTimeoutMS" => 1000,
                ],
                "driver_options" => php_array!["context" => "conn1_context_service"],
                "autoEncryption" => php_array![
                    "kmsProvider" => php_array![
                        "type" => "aws",
                        "accessKeyId" => "MONGODB_AWS_ACCESS_KEY_ID",
                        "secretAccessKey" => "MONGODB_AWS_SECRET_ACCESS_KEY",
                        "sessionToken" => "MONGODB_AWS_SESSION_TOKEN",
                    ],
                    "masterKey" => php_array!["key" => "MONGODB_AWS_MASTER_KEY"],
                    "keyVaultClient" => "my_key_vault_client_service",
                    "keyVaultNamespace" => "encryption.__keyVault",
                    "tlsOptions" => php_array![
                        "tlsCAFile" => "%kernel.project_dir%/config/certificates/mongodb-ca.pem",
                        "tlsCertificateKeyFile" => "%kernel.project_dir%/config/certificates/mongodb-client.pem",
                        "tlsCertificateKeyFilePassword" => "MONGODB_TLS_CERTIFICATE_KEY_FILE_PASSWORD",
                        "tlsDisableOCSPEndpointCheck" => false,
                    ],
                    "bypassAutoEncryption" => true,
                    "bypassQueryAnalysis" => true,
                    "encryptedFieldsMap" => php_array![
                        "encrypted.RangeTypes" => php_array![
                            "fields" => php_array![
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "lhZHItpvRkqXevh4Wtqg/g==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "intField",
                                    "bsonType" => "int",
                                    "queries" => php_array![
                                        "queryType" => "range",
                                        "contention" => 8,
                                        "min" => 5,
                                        "max" => 10,
                                    ],
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "qd9PEKIPTE2J30ev29lMpQ==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "floatField",
                                    "bsonType" => "double",
                                    "queries" => php_array![
                                        "queryType" => "range",
                                        "contention" => 8,
                                        "min" => 5.5,
                                        "max" => 10.5,
                                        "precision" => 1,
                                    ],
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "zVLg8CF4RSSu4xn7x7dOyQ==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "decimalField",
                                    "bsonType" => "decimal",
                                    "queries" => php_array![
                                        "queryType" => "range",
                                        "contention" => 8,
                                        "min" => php_array!["$numberDecimal" => "0.1"],
                                        "max" => php_array!["$numberDecimal" => "0.2"],
                                        "precision" => 2,
                                    ],
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "ySdd8lZ2QBqnwKPJTp/yLA==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "immutableDateField",
                                    "bsonType" => "date",
                                    "queries" => php_array![
                                        "queryType" => "range",
                                        "contention" => 8,
                                        "min" => php_array!["$date" => "2000-01-01T00:00:00Z"],
                                        "max" => php_array!["$date" => "2100-01-01T00:00:00Z"],
                                    ],
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "NWKI+DyES/OlNkUbJbWJ9w==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "dateField",
                                    "bsonType" => "date",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "wiiv+0K/QAquyEq3HDxRKw==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "binField",
                                    "bsonType" => "binData",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "2CSosXLSTEKaYphcSnUuCw==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "timestampField",
                                    "bsonType" => "timestamp",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "h3H6HdG3T5CK+Z2yQ4Ho+Q==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "hashField",
                                    "bsonType" => "object",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "X78UZZ/HTX2wLw4K3uG42w==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "collectionField",
                                    "bsonType" => "objectId",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "LugQL/ZXTJOl856Yacmkwg==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "boolField",
                                    "bsonType" => "bool",
                                ],
                            ],
                        ],
                        "encrypted.patients" => php_array![
                            "fields" => php_array![
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "GH25/XvYSaCgTUQLAo1hQw==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "pathologies",
                                    "bsonType" => "array",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "krVWyFlNTUOaGFMfk+s7UA==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "patientRecord.billing",
                                    "bsonType" => "object",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "X1ZaSI1GSAKnZ+sPGcmYBA==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "patientRecord.billingAmount",
                                    "bsonType" => "int",
                                    "queries" => php_array![
                                        "queryType" => "range",
                                        "contention" => 8,
                                        "min" => 100,
                                        "max" => 2000,
                                        "sparsity" => 1,
                                        "trimFactor" => 4,
                                    ],
                                ],
                            ],
                        ],
                        "encrypted.client" => php_array![
                            "fields" => php_array![
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "I0Aw18vnRGWzVS1t3uejpQ==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "name",
                                    "bsonType" => "string",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "XSPRK3vaTLmMZr9IEj/qwQ==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "clientCards",
                                    "bsonType" => "array",
                                ],
                            ],
                        ],
                    ],
                    "extraOptions" => php_array![
                        "mongocryptdURI" => "mongodb://localhost:27020",
                        "mongocryptdBypassSpawn" => true,
                        "mongocryptdSpawnPath" => "%kernel.project_dir%/bin/mongocryptd",
                        "mongocryptdSpawnArgs" => php_array![
                            "--pidfilepath=%kernel.project_dir%/var/mongocryptd.pid",
                            "--idleShutdownTimeoutSecs=60",
                        ],
                        "cryptSharedLibPath" => "%kernel.project_dir%/bin/mongo_crypt_v1.dylib",
                        "cryptSharedLibRequired" => true,
                    ],
                ],
            ],
            "conn2" => php_array!["server" => "mongodb://otherhost"],
        ],
        "document_managers" => php_array![
            "dm1" => php_array![
                "default_document_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DocumentRepository",
                "default_gridfs_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "logging" => "%kernel.debug%",
                "auto_mapping" => false,
                "filters" => php_array![
                    "disabled_filter" => php_array![
                        "class" => "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Filter\\DisabledFilter",
                        "enabled" => false,
                        "parameters" => php_array![],
                    ],
                    "basic_filter" => php_array![
                        "class" => "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Filter\\BasicFilter",
                        "enabled" => true,
                        "parameters" => php_array![],
                    ],
                    "complex_filter" => php_array![
                        "class" => "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Filter\\ComplexFilter",
                        "enabled" => true,
                        "parameters" => php_array![
                            "integer" => 1,
                            "string" => "foo",
                            "object" => php_array!["key" => "value"],
                            "array" => php_array![1, 2, 3],
                        ],
                    ],
                ],
                "metadata_cache_driver" => php_array![
                    "type" => "memcached",
                    "class" => "fooClass",
                    "host" => "host_val",
                    "port" => 1234,
                    "instance_class" => "instance_val",
                ],
                "mappings" => php_array![
                    "FooBundle" => php_array!["type" => "attribute", "mapping" => true],
                ],
                "profiler" => php_array!["enabled" => true, "pretty" => false],
                "use_transactional_flush" => false,
            ],
            "dm2" => php_array![
                "connection" => "dm2_connection",
                "database" => "db1",
                "logging" => true,
                "default_document_repository_class" => "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Repository\\CustomRepository",
                "default_gridfs_repository_class" => "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Repository\\CustomGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "auto_mapping" => false,
                "filters" => php_array![],
                "metadata_cache_driver" => php_array!["type" => "apcu"],
                "mappings" => php_array![
                    "BarBundle" => php_array![
                        "type" => "xml",
                        "dir" => "%kernel.cache_dir%",
                        "prefix" => "prefix_val",
                        "alias" => "alias_val",
                        "is_bundle" => false,
                        "mapping" => true,
                    ],
                ],
                "profiler" => php_array![
                    "enabled" => "%kernel.debug%",
                    "pretty" => "%kernel.debug%",
                ],
                "use_transactional_flush" => false,
            ],
        ],
        "resolve_target_documents" => php_array!["Foo\\BarInterface" => "Bar\\FooClass"],
        "types" => php_array![],
        "controller_resolver" => php_array!["enabled" => true, "auto_mapping" => true],
    ];

    assert_equals(expected, options, "");
}

#[rstest]
#[case::option(
    php_array![php_array!["default_document_manager" => "foo"], ],
    php_array!["default_document_manager" => "foo"],
)]
#[case::option_with_dashes(
    php_array![php_array!["default-document-manager" => "bar"], ],
    php_array!["default_document_manager" => "bar"],
)]
#[case::overridden(
    php_array![
        php_array!["default_document_manager" => "foo"],
        php_array!["default_document_manager" => "baz"],
    ],
    php_array!["default_document_manager" => "baz"],
)]
#[case::options_replaced(
    php_array![
        php_array![
            "connections" => php_array![
                "default" => php_array!["options" => php_array!["socketTimeoutMS" => 2000]],
            ],
        ],
        php_array![
            "connections" => php_array![
                "default" => php_array!["options" => php_array!["username" => "foo"]],
            ],
        ],
    ],
    php_array![
        "connections" => php_array![
            "default" => php_array!["options" => php_array!["username" => "foo"]],
        ],
    ],
)]
#[case::mappings(
    php_array![
        php_array![
            "document_managers" => php_array![
                "default" => php_array![
                    "mappings" => php_array![
                        "foomap" => php_array!["type" => "val1"],
                        "barmap" => php_array!["dir" => "val2"],
                    ],
                ],
            ],
        ],
        php_array![
            "document_managers" => php_array![
                "default" => php_array![
                    "mappings" => php_array!["barmap" => php_array!["prefix" => "val3"]],
                ],
            ],
        ],
    ],
    php_array![
        "document_managers" => php_array![
            "default" => php_array![
                "metadata_cache_driver" => php_array!["type" => "array"],
                "logging" => "%kernel.debug%",
                "profiler" => php_array![
                    "enabled" => "%kernel.debug%",
                    "pretty" => "%kernel.debug%",
                ],
                "auto_mapping" => false,
                "default_document_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DocumentRepository",
                "default_gridfs_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "filters" => php_array![],
                "mappings" => php_array![
                    "foomap" => php_array!["type" => "val1", "mapping" => true],
                    "barmap" => php_array!["prefix" => "val3", "mapping" => true],
                ],
                "use_transactional_flush" => false,
            ],
        ],
    ],
)]
#[case::connections(
    php_array![
        php_array![
            "connections" => php_array![
                "foocon" => php_array!["server" => "val1"],
                "barcon" => php_array!["options" => php_array!["username" => "val2"]],
            ],
        ],
        php_array!["connections" => php_array!["barcon" => php_array!["server" => "val3"]]],
    ],
    php_array![
        "connections" => php_array![
            "foocon" => php_array!["server" => "val1"],
            "barcon" => php_array!["server" => "val3"],
        ],
    ],
)]
#[case::connection_options(
    php_array![
        php_array![
            "connections" => php_array![
                "foocon" => php_array!["options" => php_array!["db" => "val1"]],
            ],
        ],
        php_array![
            "connections" => php_array![
                "foocon" => php_array!["options" => php_array!["replicaSet" => "val2"]],
            ],
        ],
    ],
    php_array![
        "connections" => php_array![
            "foocon" => php_array!["options" => php_array!["replicaSet" => "val2"]],
        ],
    ],
)]
#[case::read_preference_tags(
    php_array![
        php_array![
            "connections" => php_array![
                "foocon" => php_array![
                    "options" => php_array![
                        "readPreferenceTags" => php_array![
                            php_array!["dc" => "east", "use" => "reporting"],
                        ],
                    ],
                ],
            ],
        ],
        php_array![
            "connections" => php_array![
                "foocon" => php_array![
                    "options" => php_array![
                        "readPreferenceTags" => php_array![
                            php_array!["dc" => "west"],
                            php_array![],
                        ],
                    ],
                ],
            ],
        ],
    ],
    php_array![
        "connections" => php_array![
            "foocon" => php_array![
                "options" => php_array![
                    "readPreferenceTags" => php_array![
                        php_array!["dc" => "west"],
                        php_array![],
                    ],
                ],
            ],
        ],
    ],
)]
#[case::managers(
    php_array![
        php_array![
            "document_managers" => php_array![
                "foodm" => php_array!["database" => "val1"],
                "bardm" => php_array!["database" => "val2"],
            ],
        ],
        php_array![
            "document_managers" => php_array!["bardm" => php_array!["database" => "val3"]],
        ],
    ],
    php_array![
        "document_managers" => php_array![
            "foodm" => php_array![
                "database" => "val1",
                "metadata_cache_driver" => php_array!["type" => "array"],
                "logging" => "%kernel.debug%",
                "profiler" => php_array![
                    "enabled" => "%kernel.debug%",
                    "pretty" => "%kernel.debug%",
                ],
                "auto_mapping" => false,
                "default_document_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DocumentRepository",
                "default_gridfs_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "filters" => php_array![],
                "mappings" => php_array![],
                "use_transactional_flush" => false,
            ],
            "bardm" => php_array![
                "database" => "val3",
                "metadata_cache_driver" => php_array!["type" => "array"],
                "logging" => "%kernel.debug%",
                "profiler" => php_array![
                    "enabled" => "%kernel.debug%",
                    "pretty" => "%kernel.debug%",
                ],
                "auto_mapping" => false,
                "default_document_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DocumentRepository",
                "default_gridfs_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "filters" => php_array![],
                "mappings" => php_array![],
                "use_transactional_flush" => false,
            ],
        ],
    ],
)]
fn testMergeOptions(#[case] configs: PhpArray, #[case] expected: PhpArray) {
    let options = process(&configs).unwrap();

    assert_options(&expected, &options);
}

#[rstest]
#[case::connection(
    php_array![
        "connection" => php_array![
            php_array!["server" => "mongodb://abc", "id" => "foo"],
            php_array!["server" => "mongodb://def", "id" => "bar"],
        ],
    ],
    php_array![
        "connections" => php_array![
            "foo" => php_array!["server" => "mongodb://abc"],
            "bar" => php_array!["server" => "mongodb://def"],
        ],
    ],
)]
#[case::document_manager(
    php_array![
        "document_manager" => php_array![
            php_array!["connection" => "conn1", "id" => "foo"],
            php_array!["connection" => "conn2", "id" => "bar"],
        ],
    ],
    php_array![
        "document_managers" => php_array![
            "foo" => php_array![
                "connection" => "conn1",
                "metadata_cache_driver" => php_array!["type" => "array"],
                "logging" => "%kernel.debug%",
                "profiler" => php_array![
                    "enabled" => "%kernel.debug%",
                    "pretty" => "%kernel.debug%",
                ],
                "auto_mapping" => false,
                "default_document_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DocumentRepository",
                "default_gridfs_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "filters" => php_array![],
                "mappings" => php_array![],
                "use_transactional_flush" => false,
            ],
            "bar" => php_array![
                "connection" => "conn2",
                "metadata_cache_driver" => php_array!["type" => "array"],
                "logging" => "%kernel.debug%",
                "profiler" => php_array![
                    "enabled" => "%kernel.debug%",
                    "pretty" => "%kernel.debug%",
                ],
                "auto_mapping" => false,
                "default_document_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DocumentRepository",
                "default_gridfs_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "filters" => php_array![],
                "mappings" => php_array![],
                "use_transactional_flush" => false,
            ],
        ],
    ],
)]
#[case::mapping(
    php_array![
        "document_manager" => php_array![
            php_array![
                "id" => "foo",
                "connection" => "conn1",
                "mapping" => php_array!["type" => "xml", "name" => "foo-mapping"],
            ],
        ],
    ],
    php_array![
        "document_managers" => php_array![
            "foo" => php_array![
                "connection" => "conn1",
                "metadata_cache_driver" => php_array!["type" => "array"],
                "default_document_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DocumentRepository",
                "default_gridfs_repository_class" => "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository",
                "repository_factory" => "doctrine_mongodb.odm.container_repository_factory",
                "persistent_collection_factory" => Value::Null,
                "mappings" => php_array![
                    "foo-mapping" => php_array!["type" => "xml", "mapping" => true],
                ],
                "logging" => "%kernel.debug%",
                "profiler" => php_array![
                    "enabled" => "%kernel.debug%",
                    "pretty" => "%kernel.debug%",
                ],
                "auto_mapping" => false,
                "filters" => php_array![],
                "use_transactional_flush" => false,
            ],
        ],
    ],
)]
#[case::encrypted_fields_map_json(
    php_array!["connection" => php_array![php_array!["server" => "mongodb://abc", "id" => "foo", "autoEncryption" => php_array!["kmsProvider" => php_array!["type" => "local", "key" => "1234567890123456789012345678901234567890123456789012345678901234"], "encryptedFieldsMap" => r#"{
    "encrypted.patients": {
        "fields": [
            {
                "keyId": { "$binary": { "base64": "GH25/XvYSaCgTUQLAo1hQw==", "subType": "04" } },
                "path": "pathologies",
                "bsonType": "array"
            },
            {
                "keyId": { "$binary": { "base64": "krVWyFlNTUOaGFMfk+s7UA==", "subType": "04" } },
                "path": "patientRecord.billing",
                "bsonType": "object"
            },
            {
                "keyId": { "$binary": { "base64": "X1ZaSI1GSAKnZ+sPGcmYBA==", "subType": "04" } },
                "path": "patientRecord.billingAmount",
                "bsonType": "int",
                "queries": { "queryType": "range", "contention": 8, "min": 100, "max": 2000, "sparsity": 1, "trimFactor": 4 }
            }
        ]
    },
    "encrypted.client": {
        "fields": [
            {
                "keyId": { "$binary": { "base64": "I0Aw18vnRGWzVS1t3uejpQ==", "subType": "04" } },
                "path": "name",
                "bsonType": "string"
            },
            {
                "keyId": { "$binary": { "base64": "XSPRK3vaTLmMZr9IEj/qwQ==", "subType": "04" } },
                "path": "clientCards",
                "bsonType": "array"
            }
        ]
    }
}"#, ], ], ], ],
    php_array![
        "connections" => php_array![
            "foo" => php_array![
                "server" => "mongodb://abc",
                "autoEncryption" => php_array![
                    "kmsProvider" => php_array![
                        "type" => "local",
                        "key" => "1234567890123456789012345678901234567890123456789012345678901234",
                    ],
                    "encryptedFieldsMap" => php_array![
                        "encrypted.patients" => php_array![
                            "fields" => php_array![
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "GH25/XvYSaCgTUQLAo1hQw==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "pathologies",
                                    "bsonType" => "array",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "krVWyFlNTUOaGFMfk+s7UA==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "patientRecord.billing",
                                    "bsonType" => "object",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "X1ZaSI1GSAKnZ+sPGcmYBA==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "patientRecord.billingAmount",
                                    "bsonType" => "int",
                                    "queries" => php_array![
                                        "queryType" => "range",
                                        "contention" => 8,
                                        "min" => 100,
                                        "max" => 2000,
                                        "sparsity" => 1,
                                        "trimFactor" => 4,
                                    ],
                                ],
                            ],
                        ],
                        "encrypted.client" => php_array![
                            "fields" => php_array![
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "I0Aw18vnRGWzVS1t3uejpQ==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "name",
                                    "bsonType" => "string",
                                ],
                                php_array![
                                    "keyId" => php_array![
                                        "$binary" => php_array![
                                            "base64" => "XSPRK3vaTLmMZr9IEj/qwQ==",
                                            "subType" => "04",
                                        ],
                                    ],
                                    "path" => "clientCards",
                                    "bsonType" => "array",
                                ],
                            ],
                        ],
                    ],
                ],
            ],
        ],
    ],
)]
fn testNormalizeOptions(#[case] config: PhpArray, #[case] expected: PhpArray) {
    let options = process(&php_array![config]).unwrap();

    assert_options(&expected, &options);
}

#[test]
fn testPasswordAndUsernameShouldBeUnsetIfNull() {
    let config = php_array![
        "connections" => php_array![
            "conn1" => php_array![
                "server" => "mongodb://localhost",
                "options" => php_array!["username" => Value::Null, "password" => "bar"],
            ],
            "conn2" => php_array![
                "server" => "mongodb://localhost",
                "options" => php_array!["username" => "foo", "password" => Value::Null],
            ],
            "conn3" => php_array![
                "server" => "mongodb://localhost",
                "options" => php_array!["username" => Value::Null, "password" => Value::Null],
            ],
        ],
    ];

    let options = process(&php_array![config]).unwrap();

    let connection_options = |name: &str| {
        at(
            &arr(&at(&arr(&at(&options, "connections")), name)),
            "options",
        )
    };
    assert_equals(
        php_array!["password" => "bar"],
        connection_options("conn1"),
        "",
    );
    assert_equals(
        php_array!["username" => "foo"],
        connection_options("conn2"),
        "",
    );
    assert_equals(php_array![], connection_options("conn3"), "");
}

#[test]
fn testInvalidReplicaSetValue() {
    let config = php_array![
        "connections" => php_array![
            "conn1" => php_array![
                "server" => "mongodb://localhost",
                "options" => php_array!["replicaSet" => true],
            ],
        ],
    ];

    let error = process(&php_array![config]).unwrap_err();

    assert_eq!(
        error.class().name(),
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException"
    );
    assert!(
        String::from_utf8_lossy(error.get_message())
            .contains("The replicaSet option must be a string")
    );
}

#[test]
fn testNullReplicaSetValue() {
    let config = php_array![
        "connections" => php_array![
            "conn1" => php_array![
                "server" => "mongodb://localhost",
                "options" => php_array!["replicaSet" => Value::Null],
            ],
        ],
    ];

    let processed_config = process(&php_array![config]).unwrap();
    let options = at(
        &arr(&at(&arr(&at(&processed_config, "connections")), "conn1")),
        "options",
    );
    assert!(arr(&options).get(&"replicaSet".into()).is_none());
}
