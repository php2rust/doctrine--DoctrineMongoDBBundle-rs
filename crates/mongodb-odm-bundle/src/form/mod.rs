//! Port of `Doctrine\Bundle\MongoDBBundle\Form`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a service is shared by the container and the services that get it (Arc), as PHP shares objects"
)]

pub mod choice_list;
mod doctrine_mongodb_extension;
mod doctrine_mongodb_type_guesser;
pub mod types;
pub mod values;

pub use self::doctrine_mongodb_extension::{
    DoctrineMongoDBExtension, DoctrineMongoDBLoader, doctrine_mongodb_extension,
};
pub use self::doctrine_mongodb_type_guesser::DoctrineMongoDBTypeGuesser;
