//! Rust port of [doctrine/mongodb-odm-bundle](https://github.com/doctrine/DoctrineMongoDBBundle),
//! the Symfony bundle of the Doctrine MongoDB ODM: the parts
//! zenstruck/foundry's test kernel uses.
//!
//! Upstream: none

pub mod apm;
pub mod argument_resolver;
pub mod attribute;
pub mod cache_warmer;
pub mod command;
pub mod config;
pub mod container;
pub mod dependency_injection;
pub mod doctrine_mongodb_bundle;
pub mod manager_configurator;
pub mod manager_registry;
pub mod repository;
pub mod services;

pub use doctrine_mongodb_bundle::DoctrineMongoDBBundle;
pub use manager_configurator::ManagerConfigurator;
pub use manager_registry::ManagerRegistry;
