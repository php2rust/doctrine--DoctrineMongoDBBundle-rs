//! Run-time constructors of the services `DoctrineMongoDBBundle` defines.
//!
//! These are its own services and the MongoDB, ODM and bridge services its
//! configuration defines. Not upstream's: PHP's container runs `new
//! $class(...$arguments)`; a Rust container calls these.
//! [`DoctrineMongoDBBundle`](crate::DoctrineMongoDBBundle)'s `build()`
//! adds them to the container's classes.
//!
//! Each service is a PHP object that holds the Rust one
//! ([`ServiceObject`]).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared by the container and the services that get them (Arc), as PHP shares objects"
)]

pub mod object;
pub mod odm;

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, Thrown, Value};
use php2rust_doctrine_event_manager::EventManagerInterface;
use php2rust_doctrine_mongodb_odm::repository::RepositoryFactory;
use php2rust_doctrine_mongodb_odm::{Configuration, DocumentManager};
use php2rust_mongodb::Client;
use symfony_cache::dependency_injection as cache_services;
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_console::exception::Result as ConsoleResult;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::container_builder::container_of;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_doctrine_bridge::argument_resolver::entity_value_resolver::{
    ENTITY_VALUE_RESOLVER, EntityValueResolver,
};
use symfony_doctrine_bridge::attribute::map_entity::{MAP_ENTITY, MapEntity};
use symfony_doctrine_bridge::container_aware_event_manager::ContainerAwareEventManager;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_http_kernel::services::{ValueResolverObject, argument};

pub use self::object::ServiceObject;
use crate::apm::{
    COMMAND_LOGGER, CommandLogger, CommandLoggerInterface, CommandLoggerRegistry,
    PSR_COMMAND_LOGGER, STOPWATCH_COMMAND_LOGGER,
};
use crate::argument_resolver::{DocumentValueResolver, MAP_DOCUMENT, map_document};
use crate::cache_warmer::{CacheWarmer, Kind};
use crate::command::{CreateSchemaDoctrineODMCommand, DropSchemaDoctrineODMCommand};
use crate::container::psr_container_of;
use crate::manager_configurator::ManagerConfigurator;
use crate::manager_registry::ManagerRegistry;
use crate::repository::ContainerRepositoryFactory;

/// A `MongoDB\Client` service.
pub type ClientObject = ServiceObject<Client>;
/// A `Doctrine\ODM\MongoDB\DocumentManager` service.
pub type DocumentManagerObject = ServiceObject<DocumentManager>;
/// A `Doctrine\ODM\MongoDB\Configuration` service.
pub type ConfigurationObject = ServiceObject<Mutex<Configuration>>;

const CLIENT: &str = "MongoDB\\Client";
const CONFIGURATION: &str = "Doctrine\\ODM\\MongoDB\\Configuration";
const DOCUMENT_MANAGER: &str = "Doctrine\\ODM\\MongoDB\\DocumentManager";
const RESOLVE_TARGET_DOCUMENT_LISTENER: &str =
    "Doctrine\\ODM\\MongoDB\\Tools\\ResolveTargetDocumentListener";
const COMMAND_LOGGER_INTERFACE: &str = "Doctrine\\ODM\\MongoDB\\APM\\CommandLoggerInterface";

/// The document manager as a PHP object of its class.
#[must_use]
pub fn document_manager_value(document_manager: Arc<DocumentManager>) -> Value {
    DocumentManagerObject::value(
        DOCUMENT_MANAGER,
        &["Doctrine\\Persistence\\ObjectManager"],
        document_manager,
    )
}

/// A thrown PHP error as the container's error.
pub(crate) fn error(e: &Thrown) -> Error {
    Error::new(
        ErrorKind::Other(e.class.clone()),
        e.message.to_string_lossy().into_owned(),
    )
}

/// `TypeError` for an argument of the wrong type.
fn type_error(method: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #{} (${name}) must be of type {type_name}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// An argument that must be an object of the kind `of` reads.
fn required<T: ?Sized>(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
    type_name: &str,
    of: impl Fn(&Value) -> Option<Arc<T>>,
) -> Result<Arc<T>> {
    let value = argument(arguments, position, name);
    of(&value).ok_or_else(|| {
        type_error(
            &format!("{class}::__construct"),
            position,
            name,
            type_name,
            &value,
        )
    })
}

/// An array argument (`[]` when it is not given).
fn array(arguments: &PhpArray, class: &str, position: i64, name: &str) -> Result<PhpArray> {
    match argument(arguments, position, name) {
        Value::Array(array) => Ok(array),
        Value::Null => Ok(PhpArray::new()),
        other => Err(type_error(
            &format!("{class}::__construct"),
            position,
            name,
            "array",
            &other,
        )),
    }
}

/// The guard of a poisoned lock: the data as the panic left it.
#[expect(
    clippy::disallowed_methods,
    reason = "a panic in another thread leaves the data usable, as PHP has no poisoning"
)]
fn ignore_poison<T>(error: PoisonError<T>) -> T {
    error.into_inner()
}

/// The string of a value (`(string)`), lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The string pairs of an array (key => value).
fn string_map(array: &PhpArray) -> Vec<(String, String)> {
    array
        .iter()
        .map(|(key, value)| (string(&key.to_value()), string(value)))
        .collect()
}

/// A `LogicException` for a part of a service that is not ported.
fn not_ported(class: &str, what: &str) -> Error {
    Error::new(
        ErrorKind::Other("LogicException".to_owned()),
        format!("{class}: {what} is not ported."),
    )
}

/// The class's metadata, as `registry` has it or new.
fn metadata(registry: &ClassRegistry, class: &str) -> ClassMetadata {
    registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
}

/// The class's metadata with the constructor `constructor`.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = metadata(registry, class).with_constructor(constructor);
    registry.add_class(metadata);
}

/// `foreach ($iterable as $value)`: the values.
fn iterable(value: &Value) -> Result<Vec<Value>> {
    match value {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        Value::Object(object) => object.downcast_ref::<RewindableGenerator>().map_or_else(
            || Ok(Vec::new()),
            |generator| {
                generator
                    .get_iterator()
                    .map(|pair| pair.map(|(_, value)| value))
                    .collect()
            },
        ),
        _ => Ok(Vec::new()),
    }
}

/// Adds the constructors of the services to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    cache_services::register_classes(registry);
    register_registry(registry);
    register_odm(registry);
    register_document_manager(registry);
    register_loggers(registry);
    register_kernel_services(registry);
    add(registry, ContainerAwareEventManager::CLASS, |arguments| {
        odm::event_manager(arguments)
    });
    add(registry, RESOLVE_TARGET_DOCUMENT_LISTENER, |_| {
        Err(not_ported(RESOLVE_TARGET_DOCUMENT_LISTENER, "the listener"))
    });
}

fn register_registry(registry: &mut ClassRegistry) {
    add(registry, ManagerRegistry::CLASS, |arguments| {
        let class = ManagerRegistry::CLASS;
        let connections = string_map(&array(arguments, class, 1, "connections")?);
        let managers = string_map(&array(arguments, class, 2, "managers")?);
        let container = required(
            arguments,
            class,
            6,
            "container",
            "?Psr\\Container\\ContainerInterface",
            container_of,
        )?;
        Ok(ManagerRegistry::new(
            &string(&argument(arguments, 0, "name")),
            connections,
            managers,
            &string(&argument(arguments, 3, "defaultConnection")),
            &string(&argument(arguments, 4, "defaultManager")),
            &string(&argument(arguments, 5, "proxyInterfaceName")),
            container,
        )
        .value())
    });
    add(registry, ManagerConfigurator::CLASS, |arguments| {
        let enabled_filters = array(arguments, ManagerConfigurator::CLASS, 0, "enabledFilters")?
            .values()
            .map(string)
            .collect();
        Ok(ServiceObject::with_methods(
            ManagerConfigurator::CLASS,
            &[],
            Arc::new(ManagerConfigurator::new(enabled_filters)),
            odm::MANAGER_CONFIGURATOR_METHODS,
        ))
    });
    add(registry, ContainerRepositoryFactory::CLASS, |arguments| {
        let container = required(
            arguments,
            ContainerRepositoryFactory::CLASS,
            0,
            "container",
            "Psr\\Container\\ContainerInterface",
            psr_container_of,
        )?;
        let factory: Arc<dyn RepositoryFactory> =
            Arc::new(ContainerRepositoryFactory::new(container));
        Ok(ServiceObject::value(
            ContainerRepositoryFactory::CLASS,
            &["Doctrine\\ODM\\MongoDB\\Repository\\RepositoryFactory"],
            factory,
        ))
    });
}

fn register_odm(registry: &mut ClassRegistry) {
    add(registry, CLIENT, |arguments| {
        let uri = argument(arguments, 0, "uri");
        let uri = (!uri.is_null()).then(|| string(&uri));
        let client = Client::new(
            uri.as_deref(),
            &array(arguments, CLIENT, 1, "uriOptions")?,
            &array(arguments, CLIENT, 2, "driverOptions")?,
        )
        .map_err(|e| error(&e))?;
        Ok(ClientObject::value(CLIENT, &[], Arc::new(client)))
    });
    add(registry, CONFIGURATION, |_| {
        Ok(ConfigurationObject::with_methods(
            CONFIGURATION,
            &[],
            Arc::new(Mutex::new(Configuration::new())),
            odm::CONFIGURATION_METHODS,
        ))
    });
    add(registry, odm::ATTRIBUTE_DRIVER, |arguments| {
        let paths = argument(arguments, 0, "paths");
        if let Some(locator) = odm::ClassLocatorObject::of(&paths) {
            return Ok(odm::attribute_driver_of_locator(locator));
        }
        let paths = array(arguments, odm::ATTRIBUTE_DRIVER, 0, "paths")?;
        Ok(odm::attribute_driver(&paths))
    });
    add(registry, odm::CLASS_NAMES, |arguments| {
        let class_names = array(arguments, odm::CLASS_NAMES, 0, "classNames")?;
        Ok(odm::class_names(&class_names))
    });
    add(registry, odm::MAPPING_DRIVER_CHAIN, |_| {
        Ok(odm::mapping_driver_chain())
    });
    add(registry, odm::XML_DRIVER, |_| {
        Err(not_ported(odm::XML_DRIVER, "the XML mapping driver"))
    });
}

/// `DocumentManager::create($client, $config, $eventManager)`.
fn register_document_manager(registry: &mut ClassRegistry) {
    const CREATE: &str = "Doctrine\\ODM\\MongoDB\\DocumentManager::create";
    let create = MethodMetadata::public("create")
        .with_static(true)
        .with_implementation(|arguments| {
            let client = argument(arguments, 0, "client");
            let client = ClientObject::of(&client)
                .ok_or_else(|| type_error(CREATE, 0, "client", "?MongoDB\\Client", &client))?;
            let config = argument(arguments, 1, "config");
            let config = ConfigurationObject::of(&config).ok_or_else(|| {
                type_error(
                    CREATE,
                    1,
                    "config",
                    "?Doctrine\\ODM\\MongoDB\\Configuration",
                    &config,
                )
            })?;
            let config = config.lock().unwrap_or_else(ignore_poison).clone();
            let event_manager = argument(arguments, 2, "eventManager");
            let event_manager = if event_manager.is_null() {
                None
            } else {
                let service = ServiceObject::<ContainerAwareEventManager>::of(&event_manager)
                    .ok_or_else(|| {
                        type_error(
                            CREATE,
                            2,
                            "eventManager",
                            "?Doctrine\\Common\\EventManager",
                            &event_manager,
                        )
                    })?;
                let service: Arc<dyn EventManagerInterface> = service;
                Some(service)
            };
            let manager =
                DocumentManager::create(Some((*client).clone()), Some(config), event_manager)
                    .map_err(|e| error(&e))?;
            Ok(document_manager_value(manager))
        });
    let mut class = metadata(registry, DOCUMENT_MANAGER);
    class
        .methods
        .retain(|method| !method.name.eq_ignore_ascii_case("create"));
    class.methods.push(create);
    registry.add_class(class);
}

/// A command logger service.
fn command_logger(class: &'static str) -> Value {
    let logger: Arc<dyn CommandLoggerInterface> = Arc::new(CommandLogger::default());
    ServiceObject::value(class, &[COMMAND_LOGGER_INTERFACE], logger)
}

fn register_loggers(registry: &mut ClassRegistry) {
    for class in [COMMAND_LOGGER, STOPWATCH_COMMAND_LOGGER, PSR_COMMAND_LOGGER] {
        add(registry, class, move |_| Ok(command_logger(class)));
    }
    add(registry, CommandLoggerRegistry::CLASS, |arguments| {
        let loggers = iterable(&argument(arguments, 0, "commandLoggers"))?
            .iter()
            .map(|logger| {
                ServiceObject::<dyn CommandLoggerInterface>::of(logger).ok_or_else(|| {
                    type_error(
                        "Doctrine\\Bundle\\MongoDBBundle\\APM\\CommandLoggerRegistry::addLogger",
                        0,
                        "logger",
                        COMMAND_LOGGER_INTERFACE,
                        logger,
                    )
                })
            })
            .collect::<Result<_>>()?;
        Ok(ServiceObject::value(
            CommandLoggerRegistry::CLASS,
            &[],
            Arc::new(CommandLoggerRegistry::new(loggers)),
        ))
    });
}

/// A console command's constructor.
type MakeCommand = fn() -> ConsoleResult<Command>;

/// The cache warmers, commands and value resolvers.
fn register_kernel_services(registry: &mut ClassRegistry) {
    for kind in [Kind::Proxy, Kind::Hydrator, Kind::PersistentCollection] {
        add(registry, kind.class(), move |arguments| {
            let container = required(
                arguments,
                kind.class(),
                0,
                "container",
                "Symfony\\Component\\DependencyInjection\\ContainerInterface",
                container_of,
            )?;
            Ok(ServiceObject::with_methods(
                kind.class(),
                &["Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface"],
                Arc::new(CacheWarmer::new(kind, container)),
                odm::CACHE_WARMER_METHODS,
            ))
        });
    }
    let commands: [(&str, MakeCommand); 2] = [
        (
            CreateSchemaDoctrineODMCommand::CLASS,
            CreateSchemaDoctrineODMCommand::command,
        ),
        (
            DropSchemaDoctrineODMCommand::CLASS,
            DropSchemaDoctrineODMCommand::command,
        ),
    ];
    for (class, make) in commands {
        add(registry, class, move |_| {
            let command = make()
                .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
            Ok(SharedCommand::new(command).to_value())
        });
    }
    add(registry, MAP_DOCUMENT, |arguments| {
        map_document(arguments)
            .map(MapEntity::object)
            .map_err(|e| error(&e))
    });
    add(registry, ENTITY_VALUE_RESOLVER, |arguments| {
        let registry = required(
            arguments,
            ENTITY_VALUE_RESOLVER,
            0,
            "registry",
            "Doctrine\\Persistence\\ManagerRegistry",
            ManagerRegistryObject::of,
        )?;
        if !argument(arguments, 1, "expressionLanguage").is_null() {
            return Err(not_ported(
                ENTITY_VALUE_RESOLVER,
                "an ExpressionLanguage service",
            ));
        }
        let defaults = argument(arguments, 2, "defaults");
        let defaults = if defaults.is_null() {
            MapEntity::default()
        } else {
            MapEntity::of(&defaults).cloned().ok_or_else(|| {
                type_error(
                    "Symfony\\Bridge\\Doctrine\\ArgumentResolver\\EntityValueResolver::__construct",
                    2,
                    "defaults",
                    MAP_ENTITY,
                    &defaults,
                )
            })?
        };
        let type_aliases = string_map(&array(arguments, ENTITY_VALUE_RESOLVER, 3, "typeAliases")?);
        Ok(ValueResolverObject::value(EntityValueResolver::new(
            registry,
            None,
            defaults,
            type_aliases,
        )))
    });
    add(registry, DocumentValueResolver::CLASS, |arguments| {
        let resolver = required(
            arguments,
            DocumentValueResolver::CLASS,
            0,
            "entityValueResolver",
            ENTITY_VALUE_RESOLVER,
            ValueResolverObject::of,
        )?;
        Ok(ValueResolverObject::value(DocumentValueResolver::new(
            resolver,
        )))
    });
}

/// The run-time classes: a registry with the constructors of
/// [`register_classes`].
#[must_use]
pub fn run_time_classes() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
}
