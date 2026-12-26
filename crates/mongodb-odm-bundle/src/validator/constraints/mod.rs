//! Port of `Doctrine\Bundle\MongoDBBundle\Validator\Constraints`.
//!
//! Upstream: none

mod unique;

pub use self::unique::{Unique, UniqueValidator};
