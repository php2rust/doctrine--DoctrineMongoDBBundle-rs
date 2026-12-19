//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection: the
//! extension, its configuration and the compiler passes.
//!
//! Upstream: none

pub mod compiler;
pub mod configuration;
pub mod doctrine_mongodb_extension;

pub use doctrine_mongodb_extension::DoctrineMongoDBExtension;
