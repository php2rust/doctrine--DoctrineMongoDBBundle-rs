//! The constructor of the bridge's `EntityUserProvider` (feature
//! `security-bundle`), as the service object `SecurityBundle` takes.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared by the container and the services that get them (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_doctrine_bridge::security::user::entity_user_provider::{
    ENTITY_USER_PROVIDER, EntityUserProvider,
};
use symfony_security_bundle::services::ServiceObject as SecurityObject;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::bridge::manager_registry;
use super::{add, argument, string};

/// Adds the constructor of the user provider to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, ENTITY_USER_PROVIDER, |arguments| {
        let class = ENTITY_USER_PROVIDER;
        let registry = manager_registry(arguments, class)?;
        let optional = |position, name| {
            let value = argument(arguments, position, name);
            (!value.is_null()).then(|| string(&value))
        };
        let provider: Arc<dyn UserProviderInterface> = Arc::new(EntityUserProvider::new(
            registry,
            &string(&argument(arguments, 1, "classOrAlias")),
            optional(2, "property").as_deref(),
            optional(3, "managerName").as_deref(),
        ));
        Ok(SecurityObject::value(
            class,
            &[
                "Symfony\\Component\\Security\\Core\\User\\AttributesBasedUserProviderInterface",
                "Symfony\\Component\\Security\\Core\\User\\UserProviderInterface",
                "Symfony\\Component\\Security\\Core\\User\\PasswordUpgraderInterface",
            ],
            provider,
        ))
    });
}
