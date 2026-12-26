//! Rust port of [doctrine/mongodb-odm-bundle](https://github.com/doctrine/DoctrineMongoDBBundle),
//! the Symfony bundle of the Doctrine MongoDB ODM.
//!
//! Upstream: none

pub mod apm;
pub mod argument_resolver;
pub mod attribute;
pub mod cache_warmer;
pub mod command;
pub mod config;
pub mod container;
pub mod data_collector;
pub mod dependency_injection;
pub mod doctrine_mongodb_bundle;
pub mod fixture;
pub mod form;
pub mod loader;
pub mod manager_configurator;
pub mod manager_registry;
pub mod mapping;
pub mod repository;
pub mod services;
pub mod validator;
#[cfg(feature = "web-profiler")]
pub mod views;

pub use doctrine_mongodb_bundle::DoctrineMongoDBBundle;
pub use manager_configurator::ManagerConfigurator;
pub use manager_registry::ManagerRegistry;
