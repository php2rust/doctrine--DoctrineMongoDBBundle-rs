//! Port of `Doctrine\Bundle\MongoDBBundle\CacheWarmer`: the proxy,
//! hydrator and persistent collection cache warmers.
//!
//! The ODM port has no generated classes: where upstream generates them,
//! the warmers load the metadata of all documents and write nothing.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/CacheWarmer/ProxyCacheWarmer.php
//! Upstream: doctrine/mongodb-odm-bundle src/CacheWarmer/HydratorCacheWarmer.php
//! Upstream: doctrine/mongodb-odm-bundle src/CacheWarmer/PersistentCollectionCacheWarmer.php

#![expect(
    clippy::disallowed_types,
    reason = "the container is shared by the services that get it (Arc), as PHP shares objects"
)]

use std::path::Path;
use std::sync::Arc;
use std::{fmt, fs};

use php2rs_compatibility_tools::value::path::dirname_str;
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_mongodb_odm::configuration::{AUTOGENERATE_EVAL, AUTOGENERATE_NEVER};
use symfony_dependency_injection::container_interface::{ContainerProtected, InvalidBehavior};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;

use crate::container::thrown;

/// Which classes a warmer is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `ProxyCacheWarmer`.
    Proxy,
    /// `HydratorCacheWarmer`.
    Hydrator,
    /// `PersistentCollectionCacheWarmer`.
    PersistentCollection,
}

impl Kind {
    /// The warmer's class.
    pub const fn class(self) -> &'static str {
        match self {
            Self::Proxy => "Doctrine\\Bundle\\MongoDBBundle\\CacheWarmer\\ProxyCacheWarmer",
            Self::Hydrator => "Doctrine\\Bundle\\MongoDBBundle\\CacheWarmer\\HydratorCacheWarmer",
            Self::PersistentCollection => {
                "Doctrine\\Bundle\\MongoDBBundle\\CacheWarmer\\PersistentCollectionCacheWarmer"
            }
        }
    }

    /// The parameters: the directory and the generation mode.
    const fn parameters(self) -> (&'static str, &'static str) {
        match self {
            Self::Proxy => (
                "doctrine_mongodb.odm.proxy_dir",
                "doctrine_mongodb.odm.auto_generate_proxy_classes",
            ),
            Self::Hydrator => (
                "doctrine_mongodb.odm.hydrator_dir",
                "doctrine_mongodb.odm.auto_generate_hydrator_classes",
            ),
            Self::PersistentCollection => (
                "doctrine_mongodb.odm.persistent_collection_dir",
                "doctrine_mongodb.odm.auto_generate_persistent_collection_classes",
            ),
        }
    }

    /// The name in the error messages.
    const fn name(self) -> &'static str {
        match self {
            Self::Proxy => "Proxy",
            Self::Hydrator => "Hydrator",
            Self::PersistentCollection => "persistent collection",
        }
    }

    /// Whether the warmer generates the classes in this generation mode.
    const fn generates(self, mode: i64) -> bool {
        match self {
            Self::Proxy => mode != AUTOGENERATE_EVAL,
            Self::Hydrator | Self::PersistentCollection => mode == AUTOGENERATE_NEVER,
        }
    }
}

/// A cache warmer (`implements CacheWarmerInterface`, `@internal`).
pub struct CacheWarmer {
    kind: Kind,
    container: Arc<dyn ContainerProtected>,
}

impl fmt::Debug for CacheWarmer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CacheWarmer")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl CacheWarmer {
    /// `new ProxyCacheWarmer($container)` (or the class of `kind`).
    pub fn new(kind: Kind, container: Arc<dyn ContainerProtected>) -> Self {
        Self { kind, container }
    }

    /// `isOptional()`: this cache warmer is not optional.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub const fn is_optional(&self) -> bool {
        false
    }

    /// `$this->container->getParameter($name)`.
    fn parameter(&self, name: &str) -> Result<Value, Thrown> {
        self.container.get_parameter(name).map_err(|e| thrown(&e))
    }

    /// `warmUp($cacheDir, $buildDir)`: the files to preload (none).
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        _build_dir: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        let (directory, mode) = self.kind.parameters();
        // we need the directory no matter the cache generation strategy.
        let cache_dir = self
            .parameter(directory)?
            .to_php_string()
            .map_or_default(|dir| dir.to_string_lossy().into_owned());
        create_directory(&cache_dir, self.kind.name())?;

        let mode = self.parameter(mode)?;
        if !self.kind.generates(if let Value::Int(mode) = mode {
            mode
        } else {
            -1
        }) {
            return Ok(Vec::new());
        }

        let registry = self
            .container
            .get("doctrine_mongodb", InvalidBehavior::Exception)
            .map_err(|e| thrown(&e))?
            .as_ref()
            .and_then(ManagerRegistryObject::of)
            .ok_or_else(|| {
                Thrown::new(
                    "AssertionError",
                    "assert($registry instanceof ManagerRegistry)",
                    1,
                )
            })?;
        for (_, manager) in registry.get_managers()? {
            manager.get_metadata_factory().get_all_metadata()?;
        }
        Ok(Vec::new())
    }
}

/// Creates the directory, or checks that it can be written.
fn create_directory(cache_dir: &str, name: &str) -> Result<(), Thrown> {
    let path = Path::new(cache_dir);
    let message = if path.exists() {
        if !fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly()) {
            return Ok(());
        }
        format!(
            "Doctrine {name} directory ({cache_dir}) is not writable for the current system user."
        )
    } else {
        if fs::create_dir_all(path).is_ok() || path.is_dir() {
            return Ok(());
        }
        format!(
            "Unable to create the Doctrine {name} directory ({})",
            dirname_str(cache_dir)
        )
    };
    Err(Thrown::new("RuntimeException", message, 0))
}
