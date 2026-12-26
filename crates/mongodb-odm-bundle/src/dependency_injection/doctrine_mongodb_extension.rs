//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\DoctrineMongoDBExtension:
//! the connection and document manager service definitions of the
//! `doctrine_mongodb` configuration.
//!
//! `class_exists()` and `interface_exists()` look in the container's class
//! registry (what the application has installed); the installed ODM has
//! `setAutoEncryption()` and `setUseTransactionalFlush()`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DependencyInjection/DoctrineMongoDBExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "attribute configurators and loaders are shared callables (Arc), as the container stores them"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::json::encode as json_encode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, path, php_array};
use php2rs_doctrine_mongodb_odm::configuration::AUTOGENERATE_NEVER;
use php2rs_doctrine_mongodb_odm::document_manager::client_type_map;
use symfony_config::definition::ConfigurationInterface;
use symfony_config::loader::LoaderInterface;
use symfony_config::{FileLocator, composer};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassRegistry, Reflector,
};
use symfony_dependency_injection::compiler::attribute_argument;
use symfony_dependency_injection::container_builder::TrackContents;
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, Error, ErrorKind, Reference, Result,
};
use symfony_finder::fs;

use super::compiler::{fixtures_compiler_pass, service_repository_compiler_pass};
use super::configuration::Configuration;
use crate::config::{CONFIG_DIR, php_files};

/// `DoctrineMongoDBExtension::class`.
pub const CLASS: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\DependencyInjection\\DoctrineMongoDBExtension";

/// `DoctrineMongoDBExtension::CONFIGURATION_TAG`.
pub const CONFIGURATION_TAG: &str = "doctrine.odm.configuration";

const AS_DOCUMENT_LISTENER: &str = "Doctrine\\Bundle\\MongoDBBundle\\Attribute\\AsDocumentListener";
const MAP_DOCUMENT: &str = "Doctrine\\Bundle\\MongoDBBundle\\Attribute\\MapDocument";
const CONNECTION_DIAGNOSTIC: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\DataCollector\\ConnectionDiagnostic";
const ODM_FIXTURE_INTERFACE: &str = "Doctrine\\Bundle\\MongoDBBundle\\Fixture\\ODMFixtureInterface";
const XML_DRIVER: &str = "Doctrine\\Bundle\\MongoDBBundle\\Mapping\\Driver\\XmlDriver";
const SERVICE_DOCUMENT_REPOSITORY_INTERFACE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Repository\\ServiceDocumentRepositoryInterface";
const DATA_FIXTURES_LOADER: &str = "Doctrine\\Common\\DataFixtures\\Loader";
const EVENT_SUBSCRIBER: &str = "Doctrine\\Common\\EventSubscriber";
const ODM_CONFIGURATION: &str = "Doctrine\\ODM\\MongoDB\\Configuration";
const DOCUMENT_MANAGER: &str = "Doctrine\\ODM\\MongoDB\\DocumentManager";
const ATTRIBUTE_DRIVER: &str = "Doctrine\\ODM\\MongoDB\\Mapping\\Driver\\AttributeDriver";
const MAPPING_DRIVER_CHAIN: &str = "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain";
const PROXY: &str = "Doctrine\\Persistence\\Proxy";
const LAZY_LOADING_INTERFACE: &str = "ProxyManager\\Proxy\\LazyLoadingInterface";
const BSON_DOCUMENT: &str = "MongoDB\\BSON\\Document";
const CLIENT: &str = "MongoDB\\Client";
const CLEAR_ENTITY_MANAGER_WORKER_SUBSCRIBER: &str =
    "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineClearEntityManagerWorkerSubscriber";
const APCU_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const MEMCACHED_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\MemcachedAdapter";
const REDIS_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisAdapter";
const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const MESSAGE_BUS_INTERFACE: &str = "Symfony\\Component\\Messenger\\MessageBusInterface";

/// The mapping attributes of document classes, which the container excludes.
const DOCUMENT_ATTRIBUTES: [&str; 12] = [
    // Deprecated since ODM 2.16
    "Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\Document",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\EmbeddedDocument",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\MappedSuperclass",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\View",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\QueryResultDocument",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Annotations\\File",
    // New in ODM 2.16
    "Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\Document",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\EmbeddedDocument",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\MappedSuperclass",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\View",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\QueryResultDocument",
    "Doctrine\\ODM\\MongoDB\\Mapping\\Attribute\\File",
];

/// The options that become parameters.
const OVERRIDES: [&str; 10] = [
    "proxy_namespace",
    "proxy_dir",
    "auto_generate_proxy_classes",
    "hydrator_namespace",
    "hydrator_dir",
    "auto_generate_hydrator_classes",
    "default_commit_options",
    "persistent_collection_dir",
    "persistent_collection_namespace",
    "auto_generate_persistent_collection_classes",
];

/// The ODM's default `json_encode()` depth.
const JSON_DEPTH: usize = 512;

/// `$drivers`: driver type => prefix => path.
type Drivers = Vec<(String, PhpArray)>;

/// `class DoctrineMongoDBExtension extends Extension` (`@internal`).
#[derive(Debug)]
pub struct DoctrineMongoDBExtension {
    base: Extension,
    drivers: Mutex<Drivers>,
}

impl Default for DoctrineMongoDBExtension {
    fn default() -> Self {
        Self::new()
    }
}

/// `$array[$key] ?? null`.
fn get<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    array.get(&Key::from(key)).unwrap_or(&NULL)
}

/// `$array[$key]` as an array (`[]` for anything else).
fn array(array: &PhpArray, key: &str) -> PhpArray {
    get(array, key).as_array().cloned().unwrap_or_default()
}

/// `isset($array[$key])`.
fn isset(array: &PhpArray, key: &str) -> bool {
    !get(array, key).is_null()
}

/// A value as a string (PHP's string conversion of a scalar).
fn string(v: &Value) -> String {
    v.to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// A key as a string.
fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

/// `new Reference($id)` as a value.
fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// `class_exists($class)` (or `interface_exists()` with `interface`)
/// through the class registry.
fn exists(registry: &ClassRegistry, class: &str, interface: bool) -> bool {
    registry.class(class).is_some_and(|c| {
        if interface {
            c.kind == ClassKind::Interface
        } else {
            matches!(c.kind, ClassKind::Class | ClassKind::Enum)
        }
    })
}

/// `getObjectManagerElementName($name)`.
fn element_name(name: &str) -> String {
    format!("doctrine_mongodb.odm.{name}")
}

/// `getMappingResourceConfigDirectory($bundleDir)`.
fn mapping_resource_config_directory(bundle_dir: Option<&str>) -> &'static str {
    if bundle_dir.is_some_and(|dir| fs::is_dir(format!("{dir}/config/doctrine").as_bytes())) {
        return "config/doctrine";
    }

    "Resources/config/doctrine"
}

/// PHP's `\LogicException` (upstream's `use LogicException;`).
fn logic_exception(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Other("LogicException".to_owned()), message)
}

/// PHP's `\InvalidArgumentException` (upstream's `use InvalidArgumentException;`).
fn invalid_argument_exception(message: impl Into<String>) -> Error {
    Error::new(
        ErrorKind::Other("InvalidArgumentException".to_owned()),
        message,
    )
}

/// `$x !== null ? ... : ...` for an attribute argument with a default.
fn attribute_value(
    attribute: &AttributeMetadata,
    position: i64,
    name: &str,
    default: Value,
) -> Value {
    attribute_argument(attribute, position, name).unwrap_or(default)
}

/// `getMappingObjectDefaultName()`.
const MAPPING_OBJECT_DEFAULT_NAME: &str = "Document";

/// `getMappingResourceExtension()`.
const MAPPING_RESOURCE_EXTENSION: &str = "mongodb";

/// `getMetadataDriverClass($driverType)`.
fn metadata_driver_class(driver_type: &str) -> Result<&'static str> {
    Ok(match driver_type {
        "driver_chain" => MAPPING_DRIVER_CHAIN,
        "attribute" => ATTRIBUTE_DRIVER,
        "xml" => XML_DRIVER,
        _ => {
            return Err(invalid_argument_exception(format!(
                "Metadata driver not supported: \"{driver_type}\""
            )));
        }
    })
}

/// `$config[$key]`, or the first key of `$config[$list]` when it is empty.
fn default_name(config: &PhpArray, key: &str, list: &str) -> Value {
    let name = get(config, key);
    if name.is_truthy() {
        return name.clone();
    }
    array(config, list)
        .keys()
        .next()
        .map_or(Value::Null, Key::to_value)
}

/// `getODMVersion()`.
fn odm_version() -> String {
    const PACKAGE: &str = "doctrine/mongodb-odm";
    match composer::get_pretty_version(PACKAGE) {
        Ok(Some(version)) => version,
        Ok(None) => "no version".to_owned(),
        Err(_) => "unknown".to_owned(),
    }
}

impl DoctrineMongoDBExtension {
    /// `new DoctrineMongoDBExtension()`.
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
            drivers: Mutex::new(Vec::new()),
        }
    }

    /// `getNamespace()` of the extension's XML configuration.
    pub const NAMESPACE: &'static str = "http://symfony.com/schema/dic/doctrine/odm/mongodb";

    /// `getXsdValidationBasePath()`.
    pub fn get_xsd_validation_base_path() -> String {
        format!("vendor://{CONFIG_DIR}/schema")
    }

    /// The `Extension` base.
    pub const fn base(&self) -> &Extension {
        &self.base
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the drivers are plain data, so a panic while they are locked leaves them usable"
    )]
    fn drivers(&self) -> MutexGuard<'_, Drivers> {
        self.drivers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `load($configs, $container)` on the shared container.
    fn load_shared(&self, configs: &[PhpArray], shared: &SharedContainer) -> Result<()> {
        let ctx = Ctx::new(shared);
        let mut config = self
            .base
            .process_configuration(&Configuration::new(), configs)?;

        for file in [
            "mongodb.php",
            "cache_warmer.php",
            "command.php",
            "form.php",
            "logger.php",
            "profiler.php",
            "validator.php",
        ] {
            ctx.load(file)?;
        }

        self.load_managers(&mut config, &ctx.classes, &mut ctx.c())?;
        load_resolve_target_documents(&config, &ctx)?;
        register_autoconfiguration(&ctx);
        load_messenger_services(&ctx)?;
        load_entity_value_resolver_services(&ctx, &config)
    }

    /// The part of `load()` that loads the connections and the document
    /// managers.
    fn load_managers(
        &self,
        config: &mut PhpArray,
        classes: &ClassRegistry,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        let default_connection = default_name(config, "default_connection", "connections");
        container.set_parameter(
            "doctrine_mongodb.odm.default_connection",
            default_connection,
        )?;
        let default_manager = default_name(config, "default_document_manager", "document_managers");
        container.set_parameter(
            "doctrine_mongodb.odm.default_document_manager",
            default_manager.clone(),
        )?;

        let types = array(config, "types");
        if !types.is_empty() {
            container
                .get_definition("doctrine_mongodb.odm.manager_configurator.abstract")?
                .add_method_call("loadTypes", PhpArray::list([Value::from(types)]), false)?;
        }

        let native_lazy_objects = get(config, "enable_native_lazy_objects").is_truthy();
        let lazy_ghost_objects = get(config, "enable_lazy_ghost_objects").is_truthy();

        // Disable proxy class generation for PHP 8.4 native lazy objects
        if native_lazy_objects {
            config.insert(
                "auto_generate_proxy_classes",
                Value::Int(AUTOGENERATE_NEVER),
            );
            container.remove_definition("doctrine_mongodb.odm.proxy_cache_warmer");
        }

        // set some options as parameters and unset them
        override_parameters(config, container)?;

        if exists(classes, DATA_FIXTURES_LOADER, false) {
            // Autowiring fixture loader
            container
                .register_for_autoconfiguration(ODM_FIXTURE_INTERFACE)
                .add_tag(fixtures_compiler_pass::FIXTURE_TAG, PhpArray::new());
        } else {
            container.remove_definition("doctrine_mongodb.odm.symfony.fixtures.loader");
            container.remove_definition("doctrine_mongodb.odm.command.load_data_fixtures");
        }

        container.get_definition("doctrine_mongodb")?.set_argument(
            5,
            if lazy_ghost_objects {
                PROXY
            } else {
                LAZY_LOADING_INTERFACE
            },
        );

        // load the connections
        let connections = array(config, "connections");
        load_connections(&connections, container, config)?;

        let bundles = container
            .get_parameter("kernel.bundles")?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let managers = fix_managers_auto_mappings(array(config, "document_managers"), &bundles)?;

        // load the document managers
        let lazy_object_setter = match (native_lazy_objects, lazy_ghost_objects) {
            (true, _) => Some("setUseNativeLazyObject"),
            (false, true) => Some("setUseLazyGhostObject"),
            (false, false) => None,
        };
        let options = ManagerOptions {
            default_manager: &default_manager,
            default_database: get(config, "default_database"),
            lazy_object_setter,
            connections: &connections,
        };
        self.load_document_managers(&managers, &options, container)
    }

    /// `loadDocumentManagers($dmConfigs, $defaultDM, $defaultDB,
    /// $container, $lazyObjectSetter, $connections)`.
    fn load_document_managers(
        &self,
        managers: &PhpArray,
        options: &ManagerOptions<'_>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        let mut ids = PhpArray::new();
        for (name, document_manager) in managers.iter() {
            let mut document_manager = document_manager.as_array().cloned().unwrap_or_default();
            document_manager.insert("name", name.to_value());
            self.load_document_manager(&document_manager, options, container)?;
            ids.insert(
                name.clone(),
                Value::from(format!(
                    "doctrine_mongodb.odm.{}_document_manager",
                    key_string(name)
                )),
            );
        }

        container.set_parameter("doctrine_mongodb.odm.document_managers", Value::from(ids))
    }

    /// `loadDocumentManager($documentManager, $defaultDM, $defaultDB,
    /// $container, $lazyObjectSetter, $connections)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn load_document_manager(
        &self,
        document_manager: &PhpArray,
        options: &ManagerOptions<'_>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        let name = string(get(document_manager, "name"));
        let connection_name = if isset(document_manager, "connection") {
            string(get(document_manager, "connection"))
        } else {
            name.clone()
        };
        let configuration_id = format!("doctrine_mongodb.odm.{name}_configuration");
        let default_database = if isset(document_manager, "database") {
            get(document_manager, "database")
        } else {
            options.default_database
        };

        let odm_config_def = Definition::new(Some(ODM_CONFIGURATION), PhpArray::new());
        odm_config_def.add_tag(CONFIGURATION_TAG, PhpArray::new());
        container.set_definition(&configuration_id, odm_config_def.clone())?;

        // loadDocumentManagerBundlesMappingInformation():
        // reset the state of drivers. They are only used by this method and children.
        self.drivers().clear();
        self.load_mapping_information(document_manager, container)?;
        self.register_mapping_drivers(document_manager, container)?;
        load_cache_driver(
            "metadata_cache",
            &name,
            &array(document_manager, "metadata_cache_driver"),
            container,
        )?;

        let parameter = |name: &str| Value::from(format!("%doctrine_mongodb.odm.{name}%"));
        let mut methods: Vec<(&str, Value)> = vec![
            (
                "setMetadataCache",
                reference(&format!("doctrine_mongodb.odm.{name}_metadata_cache")),
            ),
            (
                "setMetadataDriverImpl",
                reference(&format!("doctrine_mongodb.odm.{name}_metadata_driver")),
            ),
            ("setProxyDir", parameter("proxy_dir")),
            ("setProxyNamespace", parameter("proxy_namespace")),
            (
                "setAutoGenerateProxyClasses",
                parameter("auto_generate_proxy_classes"),
            ),
            ("setHydratorDir", parameter("hydrator_dir")),
            ("setHydratorNamespace", parameter("hydrator_namespace")),
            (
                "setAutoGenerateHydratorClasses",
                parameter("auto_generate_hydrator_classes"),
            ),
            ("setDefaultDB", default_database.clone()),
            (
                "setDefaultCommitOptions",
                parameter("default_commit_options"),
            ),
            (
                "setDefaultDocumentRepositoryClassName",
                get(document_manager, "default_document_repository_class").clone(),
            ),
            (
                "setDefaultGridFSRepositoryClassName",
                get(document_manager, "default_gridfs_repository_class").clone(),
            ),
            (
                "setPersistentCollectionDir",
                parameter("persistent_collection_dir"),
            ),
            (
                "setPersistentCollectionNamespace",
                parameter("persistent_collection_namespace"),
            ),
            (
                "setAutoGeneratePersistentCollectionClasses",
                parameter("auto_generate_persistent_collection_classes"),
            ),
        ];

        let connection = array(options.connections, &connection_name);
        if isset(&connection, "autoEncryption") {
            let auto_encryption = array(&connection, "autoEncryption");
            let mut normalized =
                normalize_auto_encryption(&auto_encryption, &string(options.default_database))?;
            normalized.remove(&Key::from("kmsProviders"));
            methods.push(("setAutoEncryption", Value::from(normalized)));
            methods.push((
                "setKmsProvider",
                get(&auto_encryption, "kmsProvider").clone(),
            ));
            methods.push((
                "setDefaultMasterKey",
                get(&auto_encryption, "masterKey").clone(),
            ));
        }

        if let Some(setter) = options.lazy_object_setter {
            methods.push((setter, Value::Bool(true)));
        }

        methods.push((
            "setUseTransactionalFlush",
            get(document_manager, "use_transactional_flush").clone(),
        ));

        for (option, setter) in [
            ("repository_factory", "setRepositoryFactory"),
            (
                "persistent_collection_factory",
                "setPersistentCollectionFactory",
            ),
        ] {
            let service = get(document_manager, option);
            if service.is_truthy() {
                methods.push((setter, reference(&string(service))));
            }
        }

        register_command_loggers(document_manager, container)?;

        let mut enabled_filters = PhpArray::new();
        for (filter_name, filter) in array(document_manager, "filters").iter() {
            let filter = filter.as_array().cloned().unwrap_or_default();
            odm_config_def.add_method_call(
                "addFilter",
                PhpArray::list([
                    filter_name.to_value(),
                    get(&filter, "class").clone(),
                    Value::from(array(&filter, "parameters")),
                ]),
                false,
            )?;
            if get(&filter, "enabled").is_truthy() {
                let _ = enabled_filters.push(filter_name.to_value());
            }
        }

        let manager_configurator_name = format!("doctrine_mongodb.odm.{name}_manager_configurator");
        container
            .set_definition(
                &manager_configurator_name,
                Definition::child("doctrine_mongodb.odm.manager_configurator.abstract"),
            )?
            .replace_argument(0, Value::from(enabled_filters))?;

        for (method, arg) in methods {
            if odm_config_def.has_method_call(method) {
                odm_config_def.remove_method_call(method);
            }

            odm_config_def.add_method_call(method, PhpArray::list([arg]), false)?;
        }

        let manager_id = format!("doctrine_mongodb.odm.{name}_document_manager");
        let event_manager_id =
            format!("doctrine_mongodb.odm.{connection_name}_connection.event_manager");
        let manager_def = Definition::new(
            Some(DOCUMENT_MANAGER),
            PhpArray::list([
                reference(&format!(
                    "doctrine_mongodb.odm.{connection_name}_connection"
                )),
                reference(&configuration_id),
                // Document managers will share their connection's event manager
                reference(&event_manager_id),
            ]),
        );
        manager_def.set_factory(PhpArray::list([
            Value::from(DOCUMENT_MANAGER),
            Value::from("create"),
        ]));
        manager_def.add_tag("doctrine_mongodb.odm.document_manager", PhpArray::new());
        manager_def.set_public(true);

        container
            .set_definition(&manager_id, manager_def)?
            .set_configurator(PhpArray::list([
                reference(&manager_configurator_name),
                Value::from("configure"),
            ]));

        if !get(document_manager, "name").identical(options.default_manager) {
            return Ok(());
        }

        container
            .set_alias(
                "doctrine_mongodb.odm.document_manager",
                Alias::new(&manager_id, false),
            )?
            .set_public(true);

        container.set_alias(
            "doctrine_mongodb.odm.event_manager",
            Alias::new(&event_manager_id, false),
        )?;
        Ok(())
    }

    /// `loadMappingInformation($objectManager, $container)`.
    fn load_mapping_information(
        &self,
        object_manager: &PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        let mut mappings = array(object_manager, "mappings");
        if get(object_manager, "auto_mapping").is_truthy() {
            // automatically register bundle mappings
            let bundles = container.get_parameter("kernel.bundles")?;
            for bundle in bundles.as_array().into_iter().flat_map(PhpArray::keys) {
                if mappings.get(bundle).is_some_and(|m| !m.is_null()) {
                    continue;
                }

                mappings.insert(
                    bundle.clone(),
                    Value::from(php_array!["mapping" => true, "is_bundle" => true]),
                );
            }
        }

        let object_manager_name = string(get(object_manager, "name"));
        for (mapping_name, mapping_config) in mappings.iter() {
            let mapping_name = key_string(mapping_name);
            if let Some(config) = mapping_config.as_array()
                && matches!(get(config, "mapping"), Value::Bool(false))
            {
                continue;
            }

            let mut config = php_array!["dir" => false, "type" => false, "prefix" => false];
            for (key, value) in mapping_config
                .as_array()
                .into_iter()
                .flat_map(PhpArray::iter)
            {
                config.insert(key.clone(), value.clone());
            }

            let dir = container
                .get_parameter_bag()
                .resolve_value(get(&config, "dir"), &[])?;
            config.insert("dir", dir);
            // a bundle configuration is detected by realizing that the specified dir is not absolute and existing
            if !isset(&config, "is_bundle") {
                let is_bundle = !fs::is_dir(string(get(&config, "dir")).as_bytes());
                config.insert("is_bundle", Value::Bool(is_bundle));
            }

            if get(&config, "is_bundle").is_truthy() {
                let kernel_bundles = container.get_parameter("kernel.bundles")?;
                let kernel_bundles_metadata = container.get_parameter("kernel.bundles_metadata")?;
                let bundle = kernel_bundles
                    .as_array()
                    .and_then(|b| b.get(&Key::from(mapping_name.as_str())))
                    .map(string);
                let Some(bundle) = bundle else {
                    return Err(invalid_argument_exception(format!(
                        "Bundle \"{mapping_name}\" does not exist or it is not enabled."
                    )));
                };
                let bundle_metadata = kernel_bundles_metadata
                    .as_array()
                    .and_then(|m| m.get(&Key::from(mapping_name.as_str())))
                    .cloned()
                    .unwrap_or(Value::Null);

                let bundle_dir = bundle_metadata
                    .as_array()
                    .map_or_else(String::new, |m| string(get(m, "path")));
                match get_mapping_driver_bundle_config_defaults(
                    config,
                    &bundle,
                    container,
                    &bundle_dir,
                )? {
                    Some(defaults) => config = defaults,
                    None => continue,
                }
            } else if !get(&config, "type").is_truthy() {
                config.insert("type", Value::from("attribute"));
            }

            assert_valid_mapping_configuration(&config, &object_manager_name)?;
            self.set_mapping_driver_config(&config, &mapping_name)?;
        }
        Ok(())
    }

    /// `setMappingDriverConfig($mappingConfig, $mappingName)`.
    fn set_mapping_driver_config(
        &self,
        mapping_config: &PhpArray,
        mapping_name: &str,
    ) -> Result<()> {
        let mapping_directory = string(get(mapping_config, "dir"));
        if !fs::is_dir(mapping_directory.as_bytes()) {
            return Err(invalid_argument_exception(format!(
                "Invalid Doctrine mapping path given. Cannot load Doctrine mapping/bundle named \"{mapping_name}\"."
            )));
        }

        let path = fs::realpath(mapping_directory.as_bytes())
            .filter(|p| !p.is_empty())
            .map_or_else(
                || Value::from(mapping_directory.as_str()),
                |p| Value::from(String::from_utf8_lossy(&p).into_owned()),
            );
        let driver_type = string(get(mapping_config, "type"));
        let prefix =
            Key::from_value(get(mapping_config, "prefix")).unwrap_or_else(|| Key::from(""));
        let mut drivers = self.drivers();
        if let Some((_, paths)) = drivers.iter_mut().find(|(t, _)| *t == driver_type) {
            paths.insert(prefix, path);
        } else {
            let mut paths = PhpArray::new();
            paths.insert(prefix, path);
            drivers.push((driver_type, paths));
        }
        drop(drivers);
        Ok(())
    }

    /// `registerMappingDrivers($objectManager, $container)`.
    fn register_mapping_drivers(
        &self,
        object_manager: &PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        let name = string(get(object_manager, "name"));
        let chain_id = element_name(&format!("{name}_metadata_driver"));
        // configure metadata driver for each bundle based on the type of mapping files found
        let chain_driver_def = if container.has_definition(&chain_id) {
            container.get_definition(&chain_id)?
        } else {
            Definition::new(
                Some(metadata_driver_class("driver_chain")?),
                PhpArray::new(),
            )
        };

        let drivers = self.drivers().clone();
        for (driver_type, driver_paths) in drivers {
            let mapping_service = element_name(&format!("{name}_{driver_type}_metadata_driver"));
            let mapping_driver_def = if container.has_definition(&mapping_service) {
                let definition = container.get_definition(&mapping_service)?;
                let mut args = definition.arguments();
                let position = i64::from(driver_type == "attribute");
                let merged = merged_paths(&driver_paths, args.get(&Key::Int(position)))?;
                args.insert(position, merged);
                definition.set_arguments(args);
                definition
            } else {
                Definition::new(
                    Some(metadata_driver_class(&driver_type)?),
                    PhpArray::list([Value::from(PhpArray::list(driver_paths.values().cloned()))]),
                )
            };

            if mapping_driver_def
                .class()
                .is_some_and(|class| class.contains("Xml"))
            {
                let mut flipped = PhpArray::new();
                for (prefix, path) in driver_paths.iter() {
                    if let Some(path) = Key::from_value(path) {
                        flipped.insert(path, prefix.to_value());
                    }
                }
                mapping_driver_def.set_arguments(PhpArray::list([Value::from(flipped)]));
                mapping_driver_def.add_method_call(
                    "setGlobalBasename",
                    PhpArray::list([Value::from("mapping")]),
                    false,
                )?;
            }

            container.set_definition(&mapping_service, mapping_driver_def)?;

            for prefix in driver_paths.keys() {
                chain_driver_def.add_method_call(
                    "addDriver",
                    PhpArray::list([reference(&mapping_service), prefix.to_value()]),
                    false,
                )?;
            }
        }

        container.set_definition(&chain_id, chain_driver_def)?;
        Ok(())
    }
}

/// What `loadDocumentManager()` gets besides the manager's configuration.
struct ManagerOptions<'a> {
    /// `$defaultDM`.
    default_manager: &'a Value,
    /// `$defaultDB`.
    default_database: &'a Value,
    /// `$lazyObjectSetter`.
    lazy_object_setter: Option<&'static str>,
    /// `$connections`.
    connections: &'a PhpArray,
}

/// `array_merge(array_values($driverPaths), $args[$i])`.
fn merged_paths(driver_paths: &PhpArray, known: Option<&Value>) -> Result<Value> {
    let Some(known) = known.and_then(Value::as_array) else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "array_merge(): Argument #2 must be of type array, {} given",
                known.map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
        ));
    };
    let mut merged = PhpArray::list(driver_paths.values().cloned());
    for (key, value) in known.iter() {
        match key {
            Key::Int(_) => {
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    Ok(Value::from(merged))
}

/// The logging and the profiler of a document manager.
fn register_command_loggers(
    document_manager: &PhpArray,
    container: &ContainerBuilder,
) -> Result<()> {
    const TAG: &str = "doctrine_mongodb.odm.command_logger";
    let enabled = |value: &Value| -> Result<bool> {
        Ok(container
            .get_parameter_bag()
            .resolve_value(value, &[])?
            .is_truthy())
    };

    // logging
    if enabled(get(document_manager, "logging"))? {
        container
            .get_definition("doctrine_mongodb.odm.psr_command_logger")?
            .add_tag(TAG, PhpArray::new());
    }

    // profiler
    if enabled(get(&array(document_manager, "profiler"), "enabled"))? {
        for id in [
            "doctrine_mongodb.odm.data_collector.command_logger",
            "doctrine_mongodb.odm.stopwatch_command_logger",
        ] {
            container.get_definition(id)?.add_tag(TAG, PhpArray::new());
        }

        container
            .get_definition("doctrine_mongodb.odm.data_collector")?
            .add_tag(
                "data_collector",
                php_array![
                    "id" => "mongodb",
                    "template" => "@DoctrineMongoDB/Collector/mongodb.html.twig",
                ],
            );
    }
    Ok(())
}

/// The part of `load()` for `resolve_target_documents`.
fn load_resolve_target_documents(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    let documents = array(config, "resolve_target_documents");
    if documents.is_empty() {
        return Ok(());
    }

    let container = ctx.c();
    let definition =
        container.find_definition("doctrine_mongodb.odm.listeners.resolve_target_document")?;
    for (name, implementation) in documents.iter() {
        definition.add_method_call(
            "addResolveTargetDocument",
            PhpArray::list([
                name.to_value(),
                implementation.clone(),
                Value::from(PhpArray::new()),
            ]),
            false,
        )?;
    }

    // Register service has an event subscriber if implement interface
    let class = container
        .get_parameter_bag()
        .resolve_value(&definition.class().map_or(Value::Null, Value::from), &[])?;
    drop(container);
    if ctx.classes.is_a(&string(&class), EVENT_SUBSCRIBER) {
        definition.add_tag("doctrine_mongodb.odm.event_subscriber", PhpArray::new());
    } else {
        definition.add_tag(
            "doctrine_mongodb.odm.event_listener",
            php_array!["event" => "loadClassMetadata"],
        );
    }
    Ok(())
}

/// The part of `load()` that registers autoconfigurations.
fn register_autoconfiguration(ctx: &Ctx) {
    let mut container = ctx.c();
    container
        .register_for_autoconfiguration(SERVICE_DOCUMENT_REPOSITORY_INTERFACE)
        .add_tag(
            service_repository_compiler_pass::REPOSITORY_SERVICE_TAG,
            PhpArray::new(),
        );

    container.register_attribute_for_autoconfiguration(
        AS_DOCUMENT_LISTENER,
        Arc::new(
            |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                definition.add_tag(
                    "doctrine_mongodb.odm.event_listener",
                    php_array![
                        "event" => attribute_value(attribute, 0, "event", Value::Null),
                        "connection" => attribute_value(attribute, 1, "connection", Value::Null),
                        "priority" => attribute_value(attribute, 2, "priority", Value::Null),
                    ],
                );
                Ok(())
            },
        ),
    );

    // Document classes are excluded from the container by default
    for class in DOCUMENT_ATTRIBUTES {
        if exists(&ctx.classes, class, false) {
            container.register_attribute_for_autoconfiguration(
                class,
                Arc::new(
                    |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                        definition.add_tag(
                            "container.excluded",
                            php_array!["source" => format!("with #[{}] attribute", attribute.class)],
                        );
                        Ok(())
                    },
                ),
            );
        }
    }
}

/// `overrideParameters($options, $container)`: the options set as
/// parameters, and removed from the options (the parameter should be
/// referenced).
fn override_parameters(options: &mut PhpArray, container: &mut ContainerBuilder) -> Result<()> {
    for key in OVERRIDES {
        if isset(options, key)
            && let Some(value) = options.remove(&Key::from(key))
        {
            container.set_parameter(&element_name(key), value)?;
        }
    }
    Ok(())
}

/// `loadConnections($connections, $container, $config)`.
fn load_connections(
    connections: &PhpArray,
    container: &mut ContainerBuilder,
    config: &PhpArray,
) -> Result<()> {
    let mut ids = PhpArray::new();
    for (key, connection) in connections.iter() {
        let name = key_string(key);
        let connection = connection.as_array().cloned().unwrap_or_default();

        // Define an event manager for this connection
        container.set_definition(
            &format!("doctrine_mongodb.odm.{name}_connection.event_manager"),
            Definition::child("doctrine_mongodb.odm.connection.event_manager"),
        )?;

        container.set_definition(
            &format!("doctrine_mongodb.odm.{name}_configuration"),
            Definition::new(Some(ODM_CONFIGURATION), PhpArray::new()),
        )?;

        let driver_options = normalize_driver_options(&connection, config)?;
        let odm_conn_def = Definition::new(
            Some(CLIENT),
            PhpArray::list([
                get(&connection, "server").clone(),
                Value::from(array(&connection, "options")),
                Value::from(driver_options.clone()),
            ]),
        );
        odm_conn_def.set_public(true);
        let id = format!("doctrine_mongodb.odm.{name}_connection");
        container.set_definition(&id, odm_conn_def)?;
        ids.insert(key.clone(), Value::from(id.as_str()));

        // Diagnostic service
        container
            .register(
                &format!("doctrine_mongodb.odm.{name}_connection_diagnostic"),
                Some(CONNECTION_DIAGNOSTIC),
            )?
            .set_arguments(PhpArray::list([
                reference(&id),
                Value::from(driver_options),
            ]))
            .add_tag(
                "doctrine_mongodb.connection_diagnostic",
                php_array!["name" => key.to_value()],
            );
    }

    container.set_parameter("doctrine_mongodb.odm.connections", Value::from(ids))
}

/// `loadMessengerServices($container, $loader)`.
fn load_messenger_services(ctx: &Ctx) -> Result<()> {
    if !exists(&ctx.classes, MESSAGE_BUS_INTERFACE, true)
        || !exists(&ctx.classes, CLEAR_ENTITY_MANAGER_WORKER_SUBSCRIBER, false)
    {
        return Ok(());
    }

    ctx.load("messenger.php")
}

/// `loadEntityValueResolverServices($container, $loader, $config)`.
fn load_entity_value_resolver_services(ctx: &Ctx, config: &PhpArray) -> Result<()> {
    ctx.load("value_resolver.php")?;

    let mut container = ctx.c();
    if !exists(&ctx.classes, EXPRESSION_LANGUAGE, false) {
        container
            .remove_definition("doctrine_mongodb.odm.document_value_resolver.expression_language");
    }

    let controller_resolver = array(config, "controller_resolver");
    let disabled = !get(&controller_resolver, "enabled").is_truthy();
    let without_mapping = !get(&controller_resolver, "auto_mapping").is_truthy();
    if !disabled && !without_mapping {
        return Ok(());
    }

    let mapping = if without_mapping {
        Value::from(PhpArray::new())
    } else {
        Value::Null
    };
    container
        .get_definition("doctrine_mongodb.odm.entity_value_resolver")?
        .set_argument(
            2,
            Definition::new(
                Some(MAP_DOCUMENT),
                PhpArray::list([
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    mapping,
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Bool(disabled),
                ]),
            ),
        );
    drop(container);
    Ok(())
}

/// `normalizeDriverOptions($connection, $config)`.
fn normalize_driver_options(connection: &PhpArray, config: &PhpArray) -> Result<PhpArray> {
    let mut driver_options = array(connection, "driver_options");
    driver_options.insert("typeMap", Value::from(client_type_map()));

    if isset(&driver_options, "context") {
        let context = reference(&string(get(&driver_options, "context")));
        driver_options.insert("context", context);
    }

    if isset(connection, "autoEncryption") {
        let auto_encryption = normalize_auto_encryption(
            &array(connection, "autoEncryption"),
            &string(get(config, "default_database")),
        )?;
        driver_options.insert("autoEncryption", Value::from(auto_encryption));
    }

    driver_options.insert(
        "driver",
        Value::from(php_array![
            "name" => "symfony-mongodb",
            "version" => odm_version(),
        ]),
    );

    Ok(driver_options)
}

/// `normalizeAutoEncryption($autoEncryption, $defaultDB)`.
fn normalize_auto_encryption(auto_encryption: &PhpArray, default_db: &str) -> Result<PhpArray> {
    let mut auto_encryption = auto_encryption.clone();
    let mut provider_opts = array(&auto_encryption, "kmsProvider");
    let provider = provider_opts
        .remove(&Key::from("type"))
        .filter(|provider| !provider.is_null());
    let Some(provider) = provider.as_ref().and_then(Key::from_value) else {
        return Err(invalid_argument_exception(
            "The \"kmsProvider\" option must contain a \"type\" key.",
        ));
    };

    // To use "Automatic Credentials", the provider options must be an empty document.
    // Fix the empty array to an empty stdClass object, as the driver expects it.
    let provider_opts = if provider_opts.is_empty() {
        Value::from(Definition::new(Some("stdClass"), PhpArray::new()))
    } else {
        Value::from(provider_opts)
    };
    let for_provider = |value: Value| {
        let mut providers = PhpArray::new();
        providers.insert(provider.clone(), value);
        Value::from(providers)
    };

    auto_encryption.insert("kmsProviders", for_provider(provider_opts));

    if isset(&auto_encryption, "tlsOptions") {
        let tls_options = for_provider(get(&auto_encryption, "tlsOptions").clone());
        auto_encryption.insert("tlsOptions", tls_options);
    }

    auto_encryption.remove(&Key::from("kmsProvider"));
    auto_encryption.remove(&Key::from("masterKey"));

    if isset(&auto_encryption, "keyVaultClient") {
        let client = reference(&string(get(&auto_encryption, "keyVaultClient")));
        auto_encryption.insert("keyVaultClient", client);
    }

    if !isset(&auto_encryption, "keyVaultNamespace") {
        auto_encryption.insert(
            "keyVaultNamespace",
            Value::from(format!("{default_db}.datakeys")),
        );
    }

    if isset(&auto_encryption, "encryptedFieldsMap") {
        let mut map = PhpArray::new();
        for (name, value) in array(&auto_encryption, "encryptedFieldsMap").iter() {
            // Wrap the encrypted fields in a 'fields' key as required the encryptedFieldsMap structure.
            // Some values can be BSON binary, date or numbers, the extended JSON format is used to convert them BSON document.
            let json = json_encode(value, 0, JSON_DEPTH)
                .ok()
                .and_then(|encoded| encoded.json)
                .map_or(Value::Bool(false), Value::from);
            let document = Definition::new(Some(BSON_DOCUMENT), PhpArray::list([json]));
            document.set_factory(PhpArray::list([
                Value::from(BSON_DOCUMENT),
                Value::from("fromJSON"),
            ]));
            map.insert(name.clone(), Value::from(document));
        }
        auto_encryption.insert("encryptedFieldsMap", Value::from(map));
    }

    Ok(auto_encryption)
}

/// `! empty($array[$key]) ? $array[$key] : "%$parameter%"`.
fn option_or_parameter(cache_driver: &PhpArray, key: &str, parameter: &str) -> Value {
    let option = get(cache_driver, key);
    if option.is_truthy() {
        option.clone()
    } else {
        Value::from(format!("%{}%", element_name(parameter)))
    }
}

/// `$array[$key] ?? $default`.
fn option_or(cache_driver: &PhpArray, key: &str, default: &str) -> Value {
    let option = get(cache_driver, key);
    if option.is_null() {
        Value::from(default)
    } else {
        option.clone()
    }
}

/// The memcached or redis instance service of a manager: its id.
fn cache_instance(
    container: &mut ContainerBuilder,
    id: &str,
    class: &Value,
    connect: &str,
    server: [Value; 2],
) -> Result<Value> {
    let instance = Definition::new(Some(&string(class)), PhpArray::new());
    instance.add_method_call(connect, PhpArray::list(server), false)?;
    container.set_definition(id, instance)?;
    Ok(reference(id))
}

/// `loadCacheDriver($cacheName, $objectManagerName, $cacheDriver,
/// $container)` (`loadObjectManagerCacheDriver()` gives it the manager's
/// `*_driver` option).
fn load_cache_driver(
    cache_name: &str,
    object_manager_name: &str,
    cache_driver: &PhpArray,
    container: &mut ContainerBuilder,
) -> Result<()> {
    let service_id = element_name(&format!("{object_manager_name}_{cache_name}"));
    let type_ = string(get(cache_driver, "type"));
    if type_ == "service" {
        container.set_alias(
            &service_id,
            Alias::new(string(get(cache_driver, "id")), false),
        )?;
        return Ok(());
    }
    let instance_id = element_name(&format!(
        "{object_manager_name}_{}_instance",
        if type_ == "memcached" {
            "memcached"
        } else {
            "redis"
        }
    ));

    if isset(cache_driver, "namespace") {
        let cache_def = namespaced_cache_definition(&type_, cache_driver, &instance_id, container)?;
        cache_def.add_method_call(
            "setNamespace",
            PhpArray::list([get(cache_driver, "namespace").clone()]),
            false,
        )?;
        container.set_definition(&service_id, cache_def)?;
        return Ok(());
    }

    let (class, instance_class, connect, port) = match type_.as_str() {
        "memcached" => (MEMCACHED_ADAPTER, "Memcached", "addServer", "11211"),
        "redis" => (REDIS_ADAPTER, "Redis", "connect", "6379"),
        "apcu" | "array" => {
            let class = if type_ == "apcu" {
                APCU_ADAPTER
            } else {
                ARRAY_ADAPTER
            };
            let cache_def = Definition::new(Some(class), PhpArray::new());
            cache_def.set_public(false);
            container.set_definition(&service_id, cache_def)?;
            return Ok(());
        }
        _ => {
            return Err(invalid_argument_exception(format!(
                "\"{type_}\" is an unrecognized cache driver."
            )));
        }
    };
    let instance = cache_instance(
        container,
        &instance_id,
        &option_or(cache_driver, "instance_class", instance_class),
        connect,
        [
            option_or(cache_driver, "host", "localhost"),
            option_or(cache_driver, "port", port),
        ],
    )?;
    let class = string(&option_or(cache_driver, "class", class));
    let cache_def = Definition::new(Some(&class), PhpArray::list([instance]));
    cache_def.set_public(false);
    container.set_definition(&service_id, cache_def)?;
    Ok(())
}

/// The cache definition of a driver with a `namespace` option (the
/// doctrine/cache classes the parameters name).
fn namespaced_cache_definition(
    type_: &str,
    cache_driver: &PhpArray,
    instance_id: &str,
    container: &mut ContainerBuilder,
) -> Result<Definition> {
    let (kind, connect, setter) = match type_ {
        "memcached" => ("memcached", "addServer", "setMemcached"),
        "redis" | "valkey" => ("redis", "connect", "setRedis"),
        "apc" | "apcu" | "array" | "xcache" | "wincache" | "zenddata" => {
            return Ok(Definition::new(
                Some(&format!(
                    "%{}%",
                    element_name(&format!("cache.{type_}.class"))
                )),
                PhpArray::new(),
            ));
        }
        _ => {
            return Err(invalid_argument_exception(format!(
                "\"{type_}\" is an unrecognized Doctrine cache driver."
            )));
        }
    };
    let option = |key: &str, parameter: &str| option_or_parameter(cache_driver, key, parameter);
    let class = option("class", &format!("cache.{kind}.class"));
    let cache_def = Definition::new(Some(&string(&class)), PhpArray::new());
    let instance = cache_instance(
        container,
        instance_id,
        &option("instance_class", &format!("cache.{kind}_instance.class")),
        connect,
        [
            option("host", &format!("cache.{kind}_host")),
            option("port", &format!("cache.{kind}_port")),
        ],
    )?;
    cache_def.add_method_call(setter, PhpArray::list([instance]), false)?;
    Ok(cache_def)
}

/// `getMappingDriverBundleConfigDefaults($bundleConfig, $bundle, $container, $bundleDir)`:
/// `None` when no mapping information was found.
fn get_mapping_driver_bundle_config_defaults(
    mut bundle_config: PhpArray,
    bundle: &str,
    container: &mut ContainerBuilder,
    bundle_dir: &str,
) -> Result<Option<PhpArray>> {
    let classes = container.class_registry();
    let Some(class) = classes.class(bundle) else {
        return Err(Error::runtime(format!("Class \"{bundle}\" does not exist")));
    };
    let file_name = class.file.clone().unwrap_or_default();
    let bundle_class_dir = path::dirname_str(&file_name);
    let bundle_dir = if bundle_dir.is_empty() {
        bundle_class_dir.clone()
    } else {
        bundle_dir.to_owned()
    };

    if !get(&bundle_config, "type").is_truthy() {
        let mut driver = detect_metadata_driver(&bundle_dir, container)?;

        if driver.is_none() && bundle_dir != bundle_class_dir {
            driver = detect_metadata_driver(&bundle_class_dir, container)?;
        }
        bundle_config.insert("type", driver.map_or(Value::Null, Value::from));
    }

    if !get(&bundle_config, "type").is_truthy() {
        // skip this bundle, no mapping information was found.
        return Ok(None);
    }

    let driver_type = string(get(&bundle_config, "type"));
    if get(&bundle_config, "dir").is_truthy() {
        let dir = format!("{bundle_dir}/{}", string(get(&bundle_config, "dir")));
        bundle_config.insert("dir", Value::from(dir));
    } else {
        let dir = if driver_type == "attribute" {
            format!("{bundle_class_dir}/{MAPPING_OBJECT_DEFAULT_NAME}")
        } else {
            format!(
                "{bundle_dir}/{}",
                mapping_resource_config_directory(Some(&bundle_dir))
            )
        };
        bundle_config.insert("dir", Value::from(dir));
    }

    if !get(&bundle_config, "prefix").is_truthy() {
        let namespace = class
            .name
            .rsplit_once('\\')
            .map_or("", |(namespace, _)| namespace);
        bundle_config.insert(
            "prefix",
            Value::from(format!("{namespace}\\{MAPPING_OBJECT_DEFAULT_NAME}")),
        );
    }

    Ok(Some(bundle_config))
}

/// `assertValidMappingConfiguration($mappingConfig, $objectManagerName)`.
fn assert_valid_mapping_configuration(
    mapping_config: &PhpArray,
    object_manager_name: &str,
) -> Result<()> {
    if !get(mapping_config, "type").is_truthy()
        || !get(mapping_config, "dir").is_truthy()
        || !get(mapping_config, "prefix").is_truthy()
    {
        return Err(invalid_argument_exception(format!(
            "Mapping definitions for Doctrine manager \"{object_manager_name}\" require at least the \"type\", \"dir\" and \"prefix\" options."
        )));
    }

    let dir = string(get(mapping_config, "dir"));
    if !fs::is_dir(dir.as_bytes()) {
        return Err(invalid_argument_exception(format!(
            "Specified non-existing directory \"{dir}\" as Doctrine mapping source."
        )));
    }

    if !["xml", "attribute"].contains(&string(get(mapping_config, "type")).as_str()) {
        return Err(invalid_argument_exception(format!(
            "Can only configure \"xml\" or \"attribute\" through the DoctrineMongoDBBundle. Use your own bundle to configure other metadata drivers. You can register them by adding a new driver to the \"{}\" service definition.",
            element_name(&format!("{object_manager_name}_metadata_driver"))
        )));
    }
    Ok(())
}

/// `detectMetadataDriver($dir, $container)`.
fn detect_metadata_driver(
    dir: &str,
    container: &mut ContainerBuilder,
) -> Result<Option<&'static str>> {
    let config_path = mapping_resource_config_directory(Some(dir));
    let extension = MAPPING_RESOURCE_EXTENSION;

    let found = |suffix: &str| {
        !fs::glob(
            format!("{dir}/{config_path}/*.{extension}.{suffix}").as_bytes(),
            false,
        )
        .is_empty()
    };
    let driver = if found("xml") {
        "xml"
    } else if found("php") {
        "php"
    } else {
        // add the closest existing directory as a resource
        let mut resource = format!("{dir}/{config_path}");
        while !fs::is_dir(resource.as_bytes()) {
            let parent = path::dirname_str(&resource);
            if parent == resource {
                break;
            }
            resource = parent;
        }

        container.file_exists(&resource, &TrackContents::No)?;

        if container.file_exists(
            &format!("{dir}/{MAPPING_OBJECT_DEFAULT_NAME}"),
            &TrackContents::No,
        )? {
            return Ok(Some("attribute"));
        }

        return Ok(None);
    };

    container.file_exists(&format!("{dir}/{config_path}"), &TrackContents::No)?;

    Ok(Some(driver))
}

/// `fixManagersAutoMappings($managerConfigs, $bundles)`.
fn fix_managers_auto_mappings(
    mut manager_configs: PhpArray,
    bundles: &PhpArray,
) -> Result<PhpArray> {
    let auto_mapped_manager = validate_auto_mapping(&manager_configs)?;

    if let Some(auto_mapped_manager) = auto_mapped_manager {
        let mut added = Vec::new();
        'bundles: for bundle in bundles.keys() {
            for manager in manager_configs.values() {
                let mappings = manager
                    .as_array()
                    .map_or_else(PhpArray::new, |m| array(m, "mappings"));
                if mappings.get(bundle).is_some_and(|m| !m.is_null()) {
                    continue 'bundles;
                }
            }

            added.push(bundle.clone());
        }

        let mut manager = manager_configs
            .get(&auto_mapped_manager)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut mappings = array(&manager, "mappings");
        for bundle in added {
            mappings.insert(
                bundle,
                Value::from(php_array!["mapping" => true, "is_bundle" => true]),
            );
        }
        manager.insert("mappings", Value::from(mappings));
        manager.insert("auto_mapping", Value::Bool(false));
        manager_configs.insert(auto_mapped_manager, Value::from(manager));
    }

    Ok(manager_configs)
}

/// `validateAutoMapping($managerConfigs)`.
fn validate_auto_mapping(manager_configs: &PhpArray) -> Result<Option<Key>> {
    let mut auto_mapped_manager: Option<Key> = None;
    for (name, manager) in manager_configs.iter() {
        if !manager
            .as_array()
            .is_some_and(|m| get(m, "auto_mapping").is_truthy())
        {
            continue;
        }

        if let Some(auto_mapped_manager) = &auto_mapped_manager {
            return Err(logic_exception(format!(
                "You cannot enable \"auto_mapping\" on more than one manager at the same time (found in \"{}\" and \"{}\"\").",
                key_string(auto_mapped_manager),
                key_string(name)
            )));
        }

        auto_mapped_manager = Some(name.clone());
    }

    Ok(auto_mapped_manager)
}

/// The loader of the service files, over the shared container.
/// The loader of the service files, over the shared container.
struct Ctx {
    shared: SharedContainer,
    classes: Arc<ClassRegistry>,
    loader: Arc<PhpFileLoader>,
}

impl Ctx {
    /// `new PhpFileLoader($container, new FileLocator(__DIR__ . '/../../config'))`.
    fn new(shared: &SharedContainer) -> Self {
        let classes = lock(shared).class_registry();
        let dir = format!("vendor://{CONFIG_DIR}");
        let loader = PhpFileLoader::new(
            shared.clone(),
            Arc::new(FileLocator::new([dir.as_bytes()])),
            None,
            false,
        );
        for (path, php) in php_files() {
            loader.register(&path, php);
        }
        Self {
            shared: shared.clone(),
            classes,
            loader,
        }
    }

    fn c(&self) -> MutexGuard<'_, ContainerBuilder> {
        lock(&self.shared)
    }

    /// `$loader->load($file)`.
    fn load(&self, file: &str) -> Result<()> {
        self.loader
            .load(&Value::from(file), None)
            .map(|_| ())
            .map_err(|e| from_config_error(&e))
    }
}

impl ExtensionInterface for DoctrineMongoDBExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`.
    fn get_alias(&self) -> String {
        "doctrine_mongodb".to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[PhpArray],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(super::configuration::CLASS.to_owned())
    }

    /// `getConfiguration($config, $container)`.
    fn get_configuration(
        &self,
        _config: &[PhpArray],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(Configuration::new()))
    }
}
