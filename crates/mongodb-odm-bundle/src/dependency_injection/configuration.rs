//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\Configuration:
//! the `doctrine_mongodb` configuration tree.
//!
//! PHP is 8.4 and the ODM has both lazy object setters, so both
//! `enable_*_lazy_objects` options are on by default. As upstream, their
//! validation closures return nothing: an option that is set to `true`
//! becomes `null`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DependencyInjection/Configuration.php

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm::configuration::{
    AUTOGENERATE_ALWAYS, AUTOGENERATE_EVAL, AUTOGENERATE_FILE_NOT_EXISTS, AUTOGENERATE_NEVER,
};
use php2rs_doctrine_mongodb_odm::repository::DocumentRepository;
use symfony_config::definition::builder::{ArrayNodeDefinition, NodeBuilder, TreeBuilder};
use symfony_config::{Class, ConfigurationInterface, Error};

/// `Configuration::class`.
pub const CLASS: &str = "Doctrine\\Bundle\\MongoDBBundle\\DependencyInjection\\Configuration";

/// `Doctrine\ODM\MongoDB\Repository\DefaultGridFSRepository::class`.
const DEFAULT_GRID_FS_REPOSITORY: &str =
    "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository";

/// The package the deprecations name.
const PACKAGE: &str = "doctrine/mongodb-odm-bundle";

/// `json_decode()`'s default depth.
const JSON_DEPTH: usize = 512;

/// The root node, `doctrine_mongodb`.
type Root = ArrayNodeDefinition<TreeBuilder>;

/// `class Configuration implements ConfigurationInterface` (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration;

impl Configuration {
    /// `new Configuration()`.
    pub const fn new() -> Self {
        Self
    }
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("doctrine_mongodb")?;
        let root_node = tree_builder.get_root_node();

        add_document_managers_section(&root_node)?;
        add_connections_section(&root_node)?;
        add_resolve_target_documents_section(&root_node)?;
        add_types_section(&root_node)?;

        let children = root_node.children();
        children
            .scalar_node("proxy_namespace")?
            .default_value(Value::from("MongoDBODMProxies"))?;
        children
            .scalar_node("proxy_dir")?
            .default_value(Value::from(
                "%kernel.cache_dir%/doctrine/odm/mongodb/Proxies",
            ))?;
        children
            .boolean_node("enable_native_lazy_objects")?
            .default_true()?
            .info("Requires PHP 8.4+ and doctrine/mongodb-odm 2.14+")
            .set_deprecated(
                PACKAGE,
                "5.4",
                "The \"%node%\" option is deprecated and will be removed in 6.0. Native Lazy Objects are enable by default when using PHP 8.4+ and doctrine/mongodb-odm 2.14+.",
            )
            .validate()
            .if_true()
            .then(|_| Ok(Value::Null))
            .end()?;
        children
            .boolean_node("enable_lazy_ghost_objects")?
            .default_true()?
            .info("Requires doctrine/mongodb-odm 2.10+")
            .set_deprecated(
                PACKAGE,
                "5.4",
                "The \"%node%\" option is deprecated and will be removed in 6.0. Symfony Lazy Ghost Objects are enabled by default with doctrine/mongodb-odm 2.10+.",
            )
            .validate()
            .if_true()
            .then(|_| Ok(Value::Null))
            .end()?;
        children
            .scalar_node("auto_generate_proxy_classes")?
            .default_value(Value::Int(AUTOGENERATE_EVAL))?
            .before_normalization()
            .always()
            .then(|v| Ok(mode(v, AUTOGENERATE_EVAL, AUTOGENERATE_FILE_NOT_EXISTS)))
            .end()?;
        children
            .scalar_node("hydrator_namespace")?
            .default_value(Value::from("Hydrators"))?;
        children
            .scalar_node("hydrator_dir")?
            .default_value(Value::from(
                "%kernel.cache_dir%/doctrine/odm/mongodb/Hydrators",
            ))?;
        children
            .scalar_node("auto_generate_hydrator_classes")?
            .default_value(Value::Int(AUTOGENERATE_NEVER))?
            .before_normalization()
            .always()
            .then(|v| Ok(mode(v, AUTOGENERATE_NEVER, AUTOGENERATE_ALWAYS)))
            .end()?;
        children
            .scalar_node("persistent_collection_namespace")?
            .default_value(Value::from("PersistentCollections"))?;
        children
            .scalar_node("persistent_collection_dir")?
            .default_value(Value::from(
                "%kernel.cache_dir%/doctrine/odm/mongodb/PersistentCollections",
            ))?;
        children
            .scalar_node("auto_generate_persistent_collection_classes")?
            .default_value(Value::Int(AUTOGENERATE_NEVER))?;
        scalars(
            &children,
            &["default_document_manager", "default_connection"],
        )?;
        children
            .scalar_node("default_database")?
            .default_value(Value::from("default"))?;

        let default_commit_options = children
            .array_node("default_commit_options", None)?
            .add_defaults_if_not_set()
            .children();
        booleans(&default_commit_options, &["j"])?;
        integers(&default_commit_options, &["timeout"])?;
        scalars(&default_commit_options, &["w"])?;
        integers(&default_commit_options, &["wtimeout"])?;

        children
            .array_node("controller_resolver", None)?
            .can_be_disabled(None)?
            .children()
            .boolean_node("auto_mapping")?
            .default_true()?
            .info("Set to false to disable using route placeholders as lookup criteria when the object id doesn't match the argument name");

        Ok(tree_builder)
    }
}

/// `false` and `true` as autogeneration modes, any other value as it is.
fn mode(v: Value, no: i64, yes: i64) -> Value {
    match v {
        Value::Bool(false) => Value::Int(no),
        Value::Bool(true) => Value::Int(yes),
        v => v,
    }
}

/// `->scalarNode($name)->end()` for each name.
fn scalars<P: Clone>(children: &NodeBuilder<P>, names: &[&str]) -> Result<(), Error> {
    for name in names {
        children.scalar_node(name)?;
    }
    Ok(())
}

/// `->booleanNode($name)->end()` for each name.
fn booleans<P: Clone>(children: &NodeBuilder<P>, names: &[&str]) -> Result<(), Error> {
    for name in names {
        children.boolean_node(name)?;
    }
    Ok(())
}

/// `->integerNode($name)->end()` for each name.
fn integers<P: Clone>(children: &NodeBuilder<P>, names: &[&str]) -> Result<(), Error> {
    for name in names {
        children.integer_node(name)?;
    }
    Ok(())
}

/// A scalar node whose `null` is removed:
/// `->validate()->ifNull()->thenUnset()->end()`.
fn scalar_without_null<P: Clone>(children: &NodeBuilder<P>, name: &str) -> Result<(), Error> {
    children
        .scalar_node(name)?
        .validate()
        .if_null()
        .then_unset()
        .end()?;
    Ok(())
}

/// `[$key => $v]` for a string.
fn wrap(key: &'static str) -> impl Fn(Value) -> Result<Value, Error> + Send + Sync {
    move |v| {
        let mut wrapped = PhpArray::new();
        wrapped.insert(key, v);
        Ok(Value::Array(wrapped))
    }
}

/// `isset($v[$key])` of an array value.
fn isset(v: &Value, key: &str) -> bool {
    v.as_array()
        .and_then(|a| a.get(&Key::from(key)))
        .is_some_and(|x| !x.is_null())
}

/// `preg_match('/\[.*\]/', $v) || preg_match('/\{.*\}/', $v)`: an opening
/// bracket with its closing one later on the same line.
fn looks_like_json(text: &[u8]) -> bool {
    text.split(|b| *b == b'\n').any(|line| {
        [(b'[', b']'), (b'{', b'}')].iter().any(|(open, close)| {
            line.iter()
                .position(|b| b == open)
                .is_some_and(|start| line[start + 1..].contains(close))
        })
    })
}

/// `preg_match('/^.+\..+$/', $v)`: a dot with something on both sides, on
/// one line (a final newline allowed).
fn is_namespace(text: &[u8]) -> bool {
    let line = text.strip_suffix(b"\n").unwrap_or(text);
    !line.contains(&b'\n') && line.len() > 2 && line[1..line.len() - 1].contains(&b'.')
}

/// The bytes of a value's string form.
fn bytes(v: &Value) -> Vec<u8> {
    v.to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// `addDocumentManagersSection($rootNode)`: the `document_managers`
/// section.
#[expect(clippy::too_many_lines, reason = "upstream's method, node by node")]
fn add_document_managers_section(root_node: &Root) -> Result<(), Error> {
    let manager = root_node
        .fix_xml_config("document_manager", None)
        .children()
        .array_node("document_managers", None)?
        .use_attribute_as_key("id", true)
        .requires_at_least_one_element()
        .array_prototype()?
        .treat_null_like(PhpArray::new())
        .fix_xml_config("filter", None);
    let children = manager.children();
    scalars(&children, &["connection", "database"])?;
    children
        .boolean_node("logging")?
        .default_value(Value::from("%kernel.debug%"))?;
    let profiler = children
        .array_node("profiler", None)?
        .add_defaults_if_not_set()
        .treat_true_like(php_array!["enabled" => true])
        .treat_false_like(php_array!["enabled" => false])
        .children();
    for name in ["enabled", "pretty"] {
        profiler
            .boolean_node(name)?
            .default_value(Value::from("%kernel.debug%"))?;
    }
    for (name, default) in [
        (
            "default_document_repository_class",
            DocumentRepository::CLASS,
        ),
        (
            "default_gridfs_repository_class",
            DEFAULT_GRID_FS_REPOSITORY,
        ),
        (
            "repository_factory",
            "doctrine_mongodb.odm.container_repository_factory",
        ),
    ] {
        children
            .scalar_node(name)?
            .default_value(Value::from(default))?;
    }
    children
        .scalar_node("persistent_collection_factory")?
        .default_null()?;
    children.boolean_node("auto_mapping")?.default_false()?;

    let filter = children
        .array_node("filters", None)?
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .fix_xml_config("parameter", None);
    filter
        .before_normalization()
        .if_string()
        .then(wrap("class"))
        .end()?;
    // The content of the XML node is returned as the "value" key so we need to rename it
    filter
        .before_normalization()
        .if_true_with(|v: &Value| isset(v, "value"))
        .then(|v| {
            let Value::Array(mut v) = v else {
                return Ok(v);
            };
            let value = v.remove(&Key::from("value")).unwrap_or(Value::Null);
            v.insert("class", value);
            Ok(Value::Array(v))
        })
        .end()?;
    let filter_children = filter.children();
    filter_children.scalar_node("class")?.is_required()?;
    filter_children.boolean_node("enabled")?.default_false()?;
    filter_children
        .array_node("parameters", None)?
        .treat_null_like(PhpArray::new())
        .use_attribute_as_key("name", true)
        .variable_prototype()?
        .before_normalization()
        // Detect JSON object and array syntax (for XML)
        .if_true_with(|v: &Value| matches!(v, Value::String(_)) && looks_like_json(&bytes(v)))
        // Decode objects to associative arrays for consistency with YAML
        .then(|v| Ok(decode_assoc(&bytes(&v), JSON_DEPTH, false).unwrap_or(Value::Null)))
        .end()?;

    let metadata_cache_driver = children
        .array_node("metadata_cache_driver", None)?
        .add_defaults_if_not_set();
    metadata_cache_driver
        .before_normalization()
        .if_string()
        .then(wrap("type"))
        .end()?;
    let driver_children = metadata_cache_driver.children();
    driver_children
        .scalar_node("type")?
        .default_value(Value::from("array"))?;
    scalars(&driver_children, &["class", "host"])?;
    integers(&driver_children, &["port"])?;
    scalars(&driver_children, &["instance_class", "id", "namespace"])?;
    children
        .boolean_node("use_transactional_flush")?
        .default_false()?;

    let mapping = manager
        .fix_xml_config("mapping", None)
        .children()
        .array_node("mappings", None)?
        .use_attribute_as_key("name", true)
        .array_prototype()?;
    mapping
        .before_normalization()
        .if_string()
        .then(wrap("type"))
        .end()?;
    let mapping_children = mapping
        .treat_null_like(PhpArray::new())
        .treat_false_like(php_array!["mapping" => false])
        .perform_no_deep_merging()
        .children();
    mapping_children
        .scalar_node("mapping")?
        .default_value(Value::Bool(true))?;
    scalars(&mapping_children, &["type", "dir", "prefix", "alias"])?;
    booleans(&mapping_children, &["is_bundle"])?;
    Ok(())
}

/// `addConnectionsSection($rootNode)`: the `connections` section.
fn add_connections_section(root_node: &Root) -> Result<(), Error> {
    let connection = root_node
        .fix_xml_config("connection", None)
        .children()
        .array_node("connections", None)?
        .requires_at_least_one_element()
        .use_attribute_as_key("id", true)
        .array_prototype()?
        .perform_no_deep_merging()
        .children();
    scalars(&connection, &["server"])?;
    add_options(&connection)?;
    connection
        .array_node("driver_options", None)?
        .perform_no_deep_merging()
        .children()
        .scalar_node("context")?
        .default_null()?
        .set_deprecated(
            PACKAGE,
            "5.4",
            "The \"context\" driver option is deprecated and will be removed in 3.0. This option is ignored by the MongoDB driver version 2.",
        );
    add_auto_encryption(&connection)
}

/// The URI options of a connection (`options`).
fn add_options<P: Clone>(connection: &NodeBuilder<P>) -> Result<(), Error> {
    let strings = |values: &[&str]| values.iter().map(|v| Value::from(*v)).collect::<Vec<_>>();
    let node = connection
        .array_node("options", None)?
        .perform_no_deep_merging();
    let options = node.children();
    options.enum_node("authMechanism")?.values(strings(&[
        "SCRAM-SHA-1",
        "SCRAM-SHA-256",
        "MONGODB-CR",
        "MONGODB-X509",
        "PLAIN",
        "GSSAPI",
    ]))?;
    integers(&options, &["connectTimeoutMS"])?;
    scalars(&options, &["db"])?;
    scalar_without_null(&options, "authSource")?;
    booleans(&options, &["journal"])?;
    scalar_without_null(&options, "password")?;
    options.enum_node("readPreference")?.values(strings(&[
        "primary",
        "primaryPreferred",
        "secondary",
        "secondaryPreferred",
        "nearest",
    ]))?;
    let tag_set = options
        .array_node("readPreferenceTags", None)?
        .perform_no_deep_merging()
        .array_prototype()?;
    tag_set
        .before_normalization()
        // Handle readPreferenceTag XML nodes
        .if_true_with(|v: &Value| isset(v, "readPreferenceTag"))
        .then(|v| {
            let tag = v
                .as_array()
                .and_then(|a| a.get(&Key::from("readPreferenceTag")))
                .cloned()
                .unwrap_or_default();
            // Equivalent of fixXmlConfig() for inner node
            if isset(&tag, "name") {
                return Ok(Value::Array(PhpArray::list([tag])));
            }
            Ok(tag)
        })
        .end()?;
    tag_set
        .use_attribute_as_key("name", true)
        .scalar_prototype()?;
    let replica_set = options.scalar_node("replicaSet")?;
    replica_set.validate().if_null().then_unset().end()?;
    replica_set
        .validate()
        .if_true_with(|v: &Value| !matches!(v, Value::String(_) | Value::Null))
        .then_invalid("The replicaSet option must be a string or null.")
        .end()?;
    integers(&options, &["socketTimeoutMS"])?;
    booleans(
        &options,
        &[
            "ssl",
            "tls",
            "tlsAllowInvalidCertificates",
            "tlsAllowInvalidHostnames",
        ],
    )?;
    scalars(
        &options,
        &[
            "tlsCAFile",
            "tlsCertificateKeyFile",
            "tlsCertificateKeyFilePassword",
        ],
    )?;
    booleans(
        &options,
        &[
            "tlsDisableCertificateRevocationCheck",
            "tlsDisableOCSPEndpointCheck",
            "tlsInsecure",
        ],
    )?;
    scalar_without_null(&options, "username")?;
    booleans(&options, &["retryReads", "retryWrites"])?;
    scalars(&options, &["w"])?;
    integers(&options, &["wTimeoutMS"])?;
    node.validate()
        .always()
        .then(|v| Ok(without_empty(v, &["readPreferenceTags"])))
        .end()?;
    Ok(())
}

/// The array without those of `keys` that hold an empty array.
fn without_empty(v: Value, keys: &[&str]) -> Value {
    let Value::Array(mut v) = v else {
        return v;
    };
    for key in keys {
        let key = Key::from(*key);
        if v.get(&key)
            .and_then(Value::as_array)
            .is_some_and(PhpArray::is_empty)
        {
            v.remove(&key);
        }
    }
    Value::Array(v)
}

/// The `autoEncryption` options of a connection.
fn add_auto_encryption<P: Clone>(connection: &NodeBuilder<P>) -> Result<(), Error> {
    let node = connection.array_node("autoEncryption", None)?;
    let children = node.children();
    booleans(&children, &["bypassAutoEncryption"])?;
    scalars(&children, &["keyVaultClient"])?;
    children
        .scalar_node("keyVaultNamespace")?
        .validate()
        .if_true_with(|v: &Value| !is_namespace(&bytes(v)))
        .then_invalid("Invalid keyVaultNamespace format. It should be \"database.collection\".")
        .end()?;
    children
        .array_node("masterKey", None)?
        .variable_prototype()?;

    let kms_provider = children
        .array_node("kmsProvider", None)?
        .is_required()?
        .children();
    kms_provider
        .scalar_node("type")?
        .is_required()?
        .validate()
        .if_true_with(|v: &Value| {
            !["aws", "azure", "gcp", "kmip", "local"]
                .iter()
                .any(|known| v.identical(&Value::from(*known)))
        })
        .then_invalid("Invalid KMS provider type \"%s\". Valid values are \"aws\", \"azure\", \"gcp\", \"kmip\", or \"local\".")
        .end()?;
    scalars(
        &kms_provider,
        &[
            // AWS
            "accessKeyId",
            "secretAccessKey",
            "sessionToken",
            // Azure
            "tenantId",
            "clientId",
            "clientSecret",
            "keyVaultEndpoint",
            "identityPlatformEndpoint",
            "keyName",
            "keyVersion",
            // GCP
            "email",
            "privateKey",
            "endpoint",
            "projectId",
            "location",
            "keyRing",
            // Local
            "key",
        ],
    )?;
    children
        .array_node("schemaMap", None)?
        .variable_prototype()?;
    add_encrypted_fields_map(&children)?;

    let extra_options = children.array_node("extraOptions", None)?.children();
    scalars(&extra_options, &["mongocryptdURI"])?;
    booleans(&extra_options, &["mongocryptdBypassSpawn"])?;
    scalars(&extra_options, &["mongocryptdSpawnPath"])?;
    let spawn_args = extra_options.array_node("mongocryptdSpawnArgs", None)?;
    spawn_args
        .before_normalization()
        .if_string()
        .then(|v| Ok(Value::Array(PhpArray::list([v]))))
        .end()?;
    spawn_args.scalar_prototype()?.cannot_be_empty()?;
    scalars(&extra_options, &["cryptSharedLibPath"])?;
    booleans(&extra_options, &["cryptSharedLibRequired"])?;

    booleans(&children, &["bypassQueryAnalysis"])?;
    let tls_options = children.array_node("tlsOptions", None)?.children();
    scalars(
        &tls_options,
        &[
            "tlsCAFile",
            "tlsCertificateKeyFile",
            "tlsCertificateKeyFilePassword",
        ],
    )?;
    booleans(&tls_options, &["tlsDisableOCSPEndpointCheck"])?;

    node.validate()
        .always()
        .then(|v| {
            // Remove empty arrays for schemaMap, encryptedFieldsMap, extraOptions, tlsOptions
            Ok(without_empty(
                v,
                &[
                    "masterKey",
                    "schemaMap",
                    "encryptedFieldsMap",
                    "extraOptions",
                    "tlsOptions",
                ],
            ))
        })
        .end()?;
    Ok(())
}

/// The `encryptedFieldsMap` option.
fn add_encrypted_fields_map<P: Clone>(children: &NodeBuilder<P>) -> Result<(), Error> {
    let map = children
        .array_node("encryptedFieldsMap", None)?
        .use_attribute_as_key("name", false);
    map.before_normalization()
        .always()
        .then(|v| {
            // Create a PHP array representation of the Extended BSON that is later
            // converted to JSON string to create a BSON document from this JSON.
            // This lets the DI dumper transform the parameters in the string and dump it.
            if !matches!(v, Value::String(_)) {
                return Ok(v);
            }
            decode_assoc(&bytes(&v), JSON_DEPTH, false).map_err(|e| {
                Error::new(
                    Class::Other {
                        class: "JsonException".to_owned(),
                        exception: true,
                    },
                    e.message(),
                )
            })
        })
        .end()?;
    let field = map
        .array_prototype()?
        .children()
        .array_node("fields", None)?
        .array_prototype()?
        .children();
    for name in ["path", "bsonType"] {
        field.scalar_node(name)?.is_required()?.cannot_be_empty()?;
    }
    field
        .variable_node("keyId")?
        .is_required()?
        .cannot_be_empty()?;
    let queries = field.array_node("queries", None)?.children();
    queries
        .scalar_node("queryType")?
        .is_required()?
        .cannot_be_empty()?;
    for name in ["min", "max"] {
        queries.variable_node(name)?;
    }
    integers(
        &queries,
        &["sparsity", "precision", "trimFactor", "contention"],
    )
}

/// `addResolveTargetDocumentsSection($rootNode)`: the
/// `resolve_target_documents` section.
fn add_resolve_target_documents_section(root_node: &Root) -> Result<(), Error> {
    root_node
        .fix_xml_config("resolve_target_document", None)
        .children()
        .array_node("resolve_target_documents", None)?
        .use_attribute_as_key("interface", true)
        .scalar_prototype()?
        .cannot_be_empty()?;
    Ok(())
}

/// `addTypesSection($rootNode)`: the `types` section.
fn add_types_section(root_node: &Root) -> Result<(), Error> {
    let type_ = root_node
        .fix_xml_config("type", None)
        .children()
        .array_node("types", None)?
        .use_attribute_as_key("name", true)
        .array_prototype()?;
    type_
        .before_normalization()
        .if_string()
        .then(wrap("class"))
        .end()?;
    type_.children().scalar_node("class")?.is_required()?;
    Ok(())
}
