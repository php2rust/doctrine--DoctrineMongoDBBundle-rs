//! The ODM services of a document manager.
//!
//! `DoctrineMongoDBBundle`'s configuration defines them: the ODM
//! `Configuration` with the setters the container calls, the mapping
//! drivers (attribute and the chain) and the event manager.
//!
//! Rust differences:
//! - The document manager takes doctrine/event-manager's `EventManager`: it
//!   gets one that sends each event the bridge's
//!   `ContainerAwareEventManager` has listeners for to that manager, which
//!   loads its listener services when the event is first dispatched, as in
//!   PHP.
//! - `setMetadataCache()` is accepted and not used, and a persistent
//!   collection factory or client-side encryption is an error: the ODM port
//!   has none of them.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared by the container and the services that get them (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex, MutexGuard};

use php_value::{PhpArray, Thrown, Value};
use php2rust_doctrine_event_manager::{
    EventArgs, EventListener, EventListenerRegistry as _, EventManager, ListenerError,
};
use php2rust_doctrine_mongodb_odm::Configuration;
use php2rust_doctrine_mongodb_odm::mapping::attribute_driver::AttributeDriver;
use php2rust_doctrine_mongodb_odm::repository::RepositoryFactory;
use php2rust_doctrine_persistence::mapping::driver::{
    ClassLocator, ClassNames, MappingDriver, MappingDriverChain,
};
use symfony_dependency_injection::container_builder::container_of;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result as DiResult;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_doctrine_bridge::container_aware_event_manager::{
    ContainerAwareEventManager, InitialListener, ListenerRef,
};
use symfony_http_kernel::services::{arc_of, argument};

use super::object::{Method, ServiceObject};
use super::{DocumentManagerObject, string};
use crate::cache_warmer::CacheWarmer;
use crate::manager_configurator::ManagerConfigurator;

/// A `TypeError` for an argument of a method.
fn type_error(method: &str, position: usize, name: &str, type_name: &str, given: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// The argument at `position` (from 0), `null` when it is not given.
fn arg(arguments: &[Value], position: usize) -> Value {
    arguments.get(position).cloned().unwrap_or_default()
}

/// An object argument that `of` reads.
fn object<T: ?Sized>(
    arguments: &[Value],
    method: &str,
    position: usize,
    name: &str,
    type_name: &str,
    of: impl Fn(&Value) -> Option<Arc<T>>,
) -> Result<Arc<T>, Thrown> {
    let value = arg(arguments, position);
    of(&value).ok_or_else(|| type_error(method, position + 1, name, type_name, &value))
}

/// An array argument.
fn array(
    arguments: &[Value],
    method: &str,
    position: usize,
    name: &str,
) -> Result<PhpArray, Thrown> {
    match arg(arguments, position) {
        Value::Array(array) => Ok(array),
        other => Err(type_error(method, position + 1, name, "array", &other)),
    }
}

/// A string argument.
fn string_arg(
    arguments: &[Value],
    method: &str,
    position: usize,
    name: &str,
) -> Result<String, Thrown> {
    match arg(arguments, position) {
        value @ Value::String(_) => Ok(string(&value)),
        other => Err(type_error(method, position + 1, name, "string", &other)),
    }
}

/// An integer argument (a scalar in PHP's coercive mode).
fn int_arg(arguments: &[Value], method: &str, position: usize, name: &str) -> Result<i64, Thrown> {
    match arg(arguments, position) {
        Value::Int(value) => Ok(value),
        Value::Bool(value) => Ok(i64::from(value)),
        other => Err(type_error(method, position + 1, name, "int", &other)),
    }
}

/// A mapping driver service.
pub type DriverObject = ServiceObject<dyn MappingDriver>;

/// The interfaces of a mapping driver.
pub const DRIVER_INTERFACES: &[&str] = &["Doctrine\\Persistence\\Mapping\\Driver\\MappingDriver"];

/// `Doctrine\ODM\MongoDB\Mapping\Driver\AttributeDriver`.
pub const ATTRIBUTE_DRIVER: &str = AttributeDriver::CLASS;
/// `Doctrine\Bundle\MongoDBBundle\Mapping\Driver\XmlDriver`.
pub const XML_DRIVER: &str = "Doctrine\\Bundle\\MongoDBBundle\\Mapping\\Driver\\XmlDriver";
/// `Doctrine\Persistence\Mapping\Driver\MappingDriverChain`.
pub const MAPPING_DRIVER_CHAIN: &str = "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain";

/// `Doctrine\Persistence\Mapping\Driver\ClassNames`.
pub const CLASS_NAMES: &str = "Doctrine\\Persistence\\Mapping\\Driver\\ClassNames";

/// A class locator object.
pub type ClassLocatorObject = ServiceObject<dyn ClassLocator>;

/// `new ClassNames($classNames)`.
#[must_use]
pub fn class_names(class_names: &PhpArray) -> Value {
    let locator: Arc<dyn ClassLocator> =
        Arc::new(ClassNames::new(class_names.values().map(string)));
    ClassLocatorObject::value(
        CLASS_NAMES,
        &["Doctrine\\Persistence\\Mapping\\Driver\\ClassLocator"],
        locator,
    )
}

/// `new AttributeDriver($classLocator)`.
#[must_use]
pub fn attribute_driver_of_locator(locator: Arc<dyn ClassLocator>) -> Value {
    let driver: Arc<dyn MappingDriver> = Arc::new(AttributeDriver::with_class_locator(locator));
    DriverObject::value(ATTRIBUTE_DRIVER, DRIVER_INTERFACES, driver)
}

/// `new AttributeDriver($paths)`.
#[must_use]
pub fn attribute_driver(paths: &PhpArray) -> Value {
    let paths: Vec<String> = paths.values().map(string).collect();
    let driver: Arc<dyn MappingDriver> = Arc::new(AttributeDriver::new(&paths));
    DriverObject::value(ATTRIBUTE_DRIVER, DRIVER_INTERFACES, driver)
}

/// `new MappingDriverChain()`.
#[must_use]
pub fn mapping_driver_chain() -> Value {
    let chain: Arc<dyn MappingDriver> = Arc::new(MappingDriverChain::new());
    DriverObject::with_methods(
        MAPPING_DRIVER_CHAIN,
        DRIVER_INTERFACES,
        chain,
        CHAIN_METHODS,
    )
}

const CHAIN_METHODS: &[Method<dyn MappingDriver>] = &[
    ("addDriver", |chain, args| {
        const METHOD: &str =
            "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain::addDriver";
        let driver = object(
            args,
            METHOD,
            0,
            "nestedDriver",
            "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriver",
            DriverObject::of,
        )?;
        let namespace = string_arg(args, METHOD, 1, "namespace")?;
        if let Some(chain) = chain.downcast_ref::<MappingDriverChain>() {
            chain.add_driver(driver, &namespace);
        }
        Ok(Value::Null)
    }),
    ("setDefaultDriver", |chain, args| {
        const METHOD: &str =
            "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain::setDefaultDriver";
        let driver = object(
            args,
            METHOD,
            0,
            "driver",
            "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriver",
            DriverObject::of,
        )?;
        if let Some(chain) = chain.downcast_ref::<MappingDriverChain>() {
            chain.set_default_driver(driver);
        }
        Ok(Value::Null)
    }),
];

/// `ManagerConfigurator`'s methods the container calls.
pub const MANAGER_CONFIGURATOR_METHODS: &[Method<ManagerConfigurator>] = &[
    ("configure", |configurator, args| {
        let document_manager = object(
            args,
            "Doctrine\\Bundle\\MongoDBBundle\\ManagerConfigurator::configure",
            0,
            "documentManager",
            "Doctrine\\ODM\\MongoDB\\DocumentManager",
            DocumentManagerObject::of,
        )?;
        configurator.configure(&document_manager)?;
        Ok(Value::Null)
    }),
    ("loadTypes", |_, args| {
        let types = array(
            args,
            "Doctrine\\Bundle\\MongoDBBundle\\ManagerConfigurator::loadTypes",
            0,
            "types",
        )?;
        ManagerConfigurator::load_types(&types)?;
        Ok(Value::Null)
    }),
];

/// `isOptional()` and `warmUp($cacheDir, $buildDir)`.
pub const CACHE_WARMER_METHODS: &[Method<CacheWarmer>] = &[
    ("isOptional", |warmer, _| {
        Ok(Value::Bool(warmer.is_optional()))
    }),
    ("warmUp", |warmer, args| {
        let cache_dir = string(&arg(args, 0));
        let build_dir = arg(args, 1);
        let build_dir = (!build_dir.is_null()).then(|| string(&build_dir));
        let files = warmer.warm_up(&cache_dir, build_dir.as_deref())?;
        Ok(Value::from(PhpArray::list(
            files.into_iter().map(Value::from),
        )))
    }),
];

/// The guard of the configuration.
fn lock(config: &Mutex<Configuration>) -> MutexGuard<'_, Configuration> {
    config.lock().unwrap_or_else(super::ignore_poison)
}

/// A setter of the configuration for what the ODM port has not.
fn not_ported(method: &str) -> Thrown {
    Thrown::new(
        "LogicException",
        format!("Doctrine\\ODM\\MongoDB\\Configuration::{method}() is not ported."),
        0,
    )
}

/// The ODM configuration setters the container calls.
pub const CONFIGURATION_METHODS: &[Method<Mutex<Configuration>>] = &[
    ("setProxyDir", |config, args| {
        let value = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setProxyDir",
            0,
            "dir",
        )?;
        lock(config).set_proxy_dir(&value);
        Ok(Value::Null)
    }),
    ("setProxyNamespace", |config, args| {
        let value = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setProxyNamespace",
            0,
            "ns",
        )?;
        lock(config).set_proxy_namespace(&value);
        Ok(Value::Null)
    }),
    ("setHydratorDir", |config, args| {
        let value = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setHydratorDir",
            0,
            "dir",
        )?;
        lock(config).set_hydrator_dir(&value);
        Ok(Value::Null)
    }),
    ("setHydratorNamespace", |config, args| {
        let value = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setHydratorNamespace",
            0,
            "ns",
        )?;
        lock(config).set_hydrator_namespace(&value);
        Ok(Value::Null)
    }),
    ("setDefaultDB", |config, args| {
        let value = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setDefaultDB",
            0,
            "defaultDB",
        )?;
        lock(config).set_default_db(&value);
        Ok(Value::Null)
    }),
    ("setPersistentCollectionDir", |config, args| {
        let value = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setPersistentCollectionDir",
            0,
            "dir",
        )?;
        lock(config).set_persistent_collection_dir(&value);
        Ok(Value::Null)
    }),
    ("setPersistentCollectionNamespace", |config, args| {
        let value = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setPersistentCollectionNamespace",
            0,
            "ns",
        )?;
        lock(config).set_persistent_collection_namespace(&value);
        Ok(Value::Null)
    }),
    ("setAutoGenerateProxyClasses", |config, args| {
        let mode = int_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setAutoGenerateProxyClasses",
            0,
            "mode",
        )?;
        lock(config).set_auto_generate_proxy_classes(mode);
        Ok(Value::Null)
    }),
    ("setAutoGenerateHydratorClasses", |config, args| {
        let mode = int_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setAutoGenerateHydratorClasses",
            0,
            "mode",
        )?;
        lock(config).set_auto_generate_hydrator_classes(mode);
        Ok(Value::Null)
    }),
    (
        "setAutoGeneratePersistentCollectionClasses",
        |config, args| {
            let mode = int_arg(
                args,
                "Doctrine\\ODM\\MongoDB\\Configuration::setAutoGeneratePersistentCollectionClasses",
                0,
                "mode",
            )?;
            lock(config).set_auto_generate_persistent_collection_classes(mode);
            Ok(Value::Null)
        },
    ),
    ("setDefaultCommitOptions", |config, args| {
        let options = array(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setDefaultCommitOptions",
            0,
            "defaultCommitOptions",
        )?;
        lock(config).set_default_commit_options(options);
        Ok(Value::Null)
    }),
    ("setMetadataDriverImpl", |config, args| {
        let driver = object(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setMetadataDriverImpl",
            0,
            "driverImpl",
            "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriver",
            DriverObject::of,
        )?;
        lock(config).set_metadata_driver_impl(driver);
        Ok(Value::Null)
    }),
    ("setDefaultDocumentRepositoryClassName", |config, args| {
        let name = string_arg(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setDefaultDocumentRepositoryClassName",
            0,
            "className",
        )?;
        lock(config).set_default_document_repository_class_name(&name)?;
        Ok(Value::Null)
    }),
    ("setRepositoryFactory", |config, args| {
        let factory = object(
            args,
            "Doctrine\\ODM\\MongoDB\\Configuration::setRepositoryFactory",
            0,
            "repositoryFactory",
            "Doctrine\\ODM\\MongoDB\\Repository\\RepositoryFactory",
            ServiceObject::<dyn RepositoryFactory>::of,
        )?;
        lock(config).set_repository_factory(factory);
        Ok(Value::Null)
    }),
    ("setUseTransactionalFlush", |config, args| {
        lock(config).set_use_transactional_flush(arg(args, 0).is_truthy());
        Ok(Value::Null)
    }),
    ("setUseLazyGhostObject", |config, args| {
        lock(config).set_use_lazy_ghost_object(arg(args, 0).is_truthy())?;
        Ok(Value::Null)
    }),
    ("setUseNativeLazyObject", |config, args| {
        lock(config).set_use_native_lazy_object(arg(args, 0).is_truthy());
        Ok(Value::Null)
    }),
    ("setPersistentCollectionFactory", |_, _| {
        Err(not_ported("setPersistentCollectionFactory"))
    }),
    ("setAutoEncryption", |_, _| {
        Err(not_ported("setAutoEncryption"))
    }),
    ("setKmsProvider", |_, _| Err(not_ported("setKmsProvider"))),
    ("setDefaultMasterKey", |_, _| {
        Err(not_ported("setDefaultMasterKey"))
    }),
    // The ODM port keeps its metadata in memory: the cache is not used.
    ("setMetadataCache", |_, _| Ok(Value::Null)),
    // There are no GridFS files in the ODM port.
    ("setDefaultGridFSRepositoryClassName", |_, _| {
        Ok(Value::Null)
    }),
    // A filter that is configured and not enabled does nothing (see
    // ManagerConfigurator).
    ("addFilter", |_, _| Ok(Value::Null)),
];

/// An event listener service of the event manager.
pub type ListenerObject = ServiceObject<dyn EventListener>;

/// The event manager service: the bridge's manager, and the events it
/// has listeners for.
pub struct EventManagerService {
    /// The bridge's manager.
    pub manager: Arc<ContainerAwareEventManager>,
    /// The events of its listeners, as the constructor got them.
    pub events: Vec<String>,
}

/// A listener that sends an event to the bridge's manager.
struct Forward(Arc<ContainerAwareEventManager>);

impl EventListener for Forward {
    fn call(&self, event_name: &str, event_args: &dyn EventArgs) -> Result<(), ListenerError> {
        self.0.try_dispatch_event(event_name, Some(event_args))
    }

    fn class(&self) -> &'static str {
        ContainerAwareEventManager::CLASS
    }
}

impl EventManagerService {
    /// The event manager the document manager gets.
    #[must_use]
    pub fn event_manager(&self) -> EventManager {
        let mut manager = EventManager::new();
        let forward: Arc<dyn EventListener> = Arc::new(Forward(Arc::clone(&self.manager)));
        let events: Vec<&str> = self.events.iter().map(String::as_str).collect();
        manager.add_event_listener(&events, forward);
        manager
    }
}

/// A function that gets a service of `ContainerAwareEventManager`'s
/// container.
type GetService = Arc<dyn Fn(&str) -> Result<Value, ListenerError> + Send + Sync>;

/// `ContainerAwareEventManager`'s `ContainerInterface $container`: a
/// service locator, or the `service_container` itself.
fn listener_container(container: &Value, class: &str) -> DiResult<GetService> {
    if let Some(locator) = arc_of::<ServiceLocator>(container) {
        return Ok(Arc::new(move |id: &str| {
            locator
                .get(id)
                .map_err(|e| Box::new(Thrown::new(e.class(), e.message(), 0)) as ListenerError)
        }));
    }
    if let Some(container) = container_of(container) {
        return Ok(Arc::new(move |id: &str| {
            container
                .get(id, InvalidBehavior::Exception)
                .map(Option::unwrap_or_default)
                .map_err(|e| Box::new(Thrown::new(e.class(), e.message(), 0)) as ListenerError)
        }));
    }
    Err(super::type_error(
        &format!("{class}::__construct"),
        0,
        "container",
        "Psr\\Container\\ContainerInterface",
        container,
    ))
}

/// `new ContainerAwareEventManager($container, $listeners)`.
pub fn event_manager(arguments: &PhpArray) -> DiResult<Value> {
    let class = ContainerAwareEventManager::CLASS;
    let locator = listener_container(&argument(arguments, 0, "container"), class)?;
    let mut events: Vec<String> = Vec::new();
    let mut listeners = Vec::new();
    for entry in super::array(arguments, class, 1, "listeners")?.values() {
        let Value::Array(entry) = entry else {
            listeners.push(InitialListener::Other(entry.debug_type()));
            continue;
        };
        let mut values = entry.values();
        match (values.next(), values.next()) {
            (Some(Value::Array(names)), Some(Value::String(id))) => {
                let names: Vec<String> = names.values().map(string).collect();
                for name in &names {
                    if !events.contains(name) {
                        events.push(name.clone());
                    }
                }
                listeners.push(InitialListener::Listener(
                    names,
                    ListenerRef::Service(id.to_string_lossy().into_owned()),
                ));
            }
            _ => listeners.push(InitialListener::Other("array".to_owned())),
        }
    }
    let locate = move |id: &str| -> Result<Arc<dyn EventListener>, ListenerError> {
        let value = locator(id)?;
        ListenerObject::of(&value).ok_or_else(|| {
            Box::new(Thrown::new(
                "TypeError",
                format!(
                    "The listener \"{id}\" is a {}, not an event listener",
                    value.debug_type()
                ),
                0,
            )) as ListenerError
        })
    };
    let manager = ContainerAwareEventManager::new(Arc::new(locate), listeners);
    Ok(ServiceObject::value(
        class,
        &["Doctrine\\Common\\EventManager"],
        Arc::new(EventManagerService {
            manager: Arc::new(manager),
            events,
        }),
    ))
}
