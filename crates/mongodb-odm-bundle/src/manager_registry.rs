//! Port of `Doctrine\Bundle\MongoDBBundle\ManagerRegistry`: the
//! `doctrine_mongodb` service.
//!
//! It is the bridge's `ManagerRegistry` over the container, which holds
//! the connections (a `MongoDB\Client`) and the document managers as PHP
//! objects ([`ClientObject`], [`DocumentManagerObject`]). Resetting a
//! manager removes the built service, so that the next `get()` builds a new
//! one (PHP resets the lazy object in place).
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/ManagerRegistry.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry shares the container and its services (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_persistence::php_reflection::{ClassInfo, register_class};
use php2rs_doctrine_persistence::{
    AbstractManagerRegistry, ManagerRegistry as _, ManagerRegistryState, Service,
};
use symfony_dependency_injection::container_interface::{ContainerProtected, InvalidBehavior};
use symfony_dependency_injection::service_object::{
    initialize_lazy_object, is_uninitialized_lazy_object,
};
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_doctrine_bridge::manager_registry::{
    ManagerContainer, ManagerRegistry as BaseManagerRegistry,
};
use symfony_doctrine_bridge::manager_registry_object::{ManagerRegistryObject, Method};

use crate::container::thrown;
use crate::services::{ClientObject, DocumentManagerObject};

/// The interfaces of the `doctrine_mongodb` service.
const INTERFACES: &[&str] = &[
    "Doctrine\\Persistence\\ManagerRegistry",
    "Doctrine\\Persistence\\ConnectionRegistry",
    "Doctrine\\Persistence\\AbstractManagerRegistry",
    "Symfony\\Bridge\\Doctrine\\ManagerRegistry",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// Declares `ProxyManager`'s interfaces in persistence's class registry, once:
/// `getManagerForClass()` reflects on the proxy interface, which exists in
/// PHP because the ODM requires `friendsofphp/proxy-manager-lts`.
fn register_proxy_interfaces() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_class(ClassInfo::interface("ProxyManager\\Proxy\\ProxyInterface"));
        register_class(
            ClassInfo::interface("ProxyManager\\Proxy\\LazyLoadingInterface")
                .implements("ProxyManager\\Proxy\\ProxyInterface"),
        );
    });
}

/// The container, as the registry reads it.
struct Container(Arc<dyn ContainerProtected>);

impl ManagerContainer for Container {
    fn get(&self, id: &str) -> Result<Service, Thrown> {
        let value = self
            .0
            .get(id, InvalidBehavior::Exception)
            .map_err(|e| thrown(&e))?
            .unwrap_or_default();
        // A lazy manager service is a proxy: the registry gives the real
        // manager.
        let value = initialize_lazy_object(&value).map_err(|e| thrown(&e))?;
        if let Some(manager) = DocumentManagerObject::of(&value) {
            return Ok(Service::Manager(manager));
        }
        if let Some(manager) = ObjectManagerObject::manager_of(&value) {
            return Ok(Service::Manager(manager));
        }
        if let Some(client) = ClientObject::of(&value) {
            let client: Arc<dyn Any + Send + Sync> = client;
            return Ok(Service::Connection(client));
        }
        Err(Thrown::new(
            "AssertionError",
            format!(
                "The service \"{id}\" is a {}, not a connection or an object manager",
                value.debug_type()
            ),
            1,
        ))
    }

    fn initialized(&self, id: &str) -> bool {
        self.0.initialized(id)
    }

    fn reset(&self, id: &str) -> Result<(), Thrown> {
        // A lazy manager is reset in place in PHP; here the next get()
        // builds a new one.
        let _ = self.0.set(id, None);
        Ok(())
    }
}

/// `class ManagerRegistry extends BaseManagerRegistry implements
/// ResetInterface`.
pub struct ManagerRegistry {
    base: BaseManagerRegistry,
    container: Arc<dyn ContainerProtected>,
}

impl fmt::Debug for ManagerRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManagerRegistry")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl ManagerRegistry {
    /// `ManagerRegistry::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\ManagerRegistry";

    /// `new ManagerRegistry($name, $connections, $managers,
    /// $defaultConnection, $defaultManager, $proxyInterfaceName,
    /// $container)`.
    pub fn new(
        name: &str,
        connections: Vec<(String, String)>,
        managers: Vec<(String, String)>,
        default_connection: &str,
        default_manager: &str,
        proxy_interface_name: &str,
        container: Arc<dyn ContainerProtected>,
    ) -> Self {
        register_proxy_interfaces();
        let state = ManagerRegistryState::new(
            name,
            connections,
            managers,
            default_connection,
            default_manager,
            Some(proxy_interface_name.to_owned()),
        );
        Self {
            base: BaseManagerRegistry::new(state, Arc::new(Container(Arc::clone(&container)))),
            container,
        }
    }

    /// `reset()`: clears all document managers.
    pub fn reset(&self) -> Result<(), Thrown> {
        for (manager_name, service_id) in self.get_manager_names() {
            self.reset_or_clear_manager(&manager_name, &service_id)?;
        }
        Ok(())
    }

    /// `resetOrClearManager($managerName, $serviceId)`.
    fn reset_or_clear_manager(&self, manager_name: &str, service_id: &str) -> Result<(), Thrown> {
        if !self.container.initialized(service_id) {
            return Ok(());
        }

        let manager = self
            .container
            .get(service_id, InvalidBehavior::Exception)
            .map_err(|e| thrown(&e))?
            .unwrap_or_default();

        // `$manager instanceof LazyLoadingInterface || $manager instanceof
        // LazyObjectInterface`
        if is_uninitialized_lazy_object(&manager) || is_lazy(&manager) {
            self.reset_manager(Some(manager_name))?;
            return Ok(());
        }

        let manager = match self.base.container().get(service_id)? {
            Service::Manager(manager) => manager,
            Service::Connection(_) => return Err(not_a_document_manager()),
        };
        // A test double is an ObjectManager that is always open.
        if document_manager_of(Arc::clone(&manager)).is_some_and(|dm| !dm.is_open()) {
            return Ok(());
        }

        manager.clear()
    }

    /// The service: an object with `reset()`.
    #[must_use]
    pub fn value(self) -> Value {
        let registry = Arc::new(self);
        let reset = Arc::clone(&registry);
        let reset: Method = Arc::new(move |_| reset.reset().map(|()| Value::Null));
        ManagerRegistryObject::value(Self::CLASS, INTERFACES, registry, vec![("reset", reset)])
    }
}

/// Whether the value is a lazy proxy of the container, initialized or not:
/// initializing it gives another object.
fn is_lazy(value: &Value) -> bool {
    initialize_lazy_object(value).is_ok_and(|real| !real.identical(value))
}

fn not_a_document_manager() -> Thrown {
    Thrown::new(
        "AssertionError",
        "assert($manager instanceof DocumentManager)",
        1,
    )
}

impl AbstractManagerRegistry for ManagerRegistry {
    fn registry_state(&self) -> &ManagerRegistryState {
        self.base.registry_state()
    }

    fn get_service(&self, name: &str) -> Result<Service, Thrown> {
        self.base.get_service(name)
    }

    fn reset_service(&self, name: &str) {
        self.base.reset_service(name);
    }
}
