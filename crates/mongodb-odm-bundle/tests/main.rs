//! Tests of php2rust-doctrine-mongodb-odm-bundle: the upstream tests,
//! ported, and the recordings of `scripts/record.sh`. One binary; each
//! `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod both_bundles_test;
mod cache_warmer_test;
mod compiler {
    mod doctrine_mongodb_mappings_pass_test;
}
mod configuration_recorded;
mod configuration_test;
mod container_test;
mod di_support;
mod doctrine_mongodb_extension_test;
mod dump;
mod extension_recorded;
mod kernel_test;
mod manager_registry_test;
mod repository {
    mod container_repository_factory_test;
}
mod service_repository_test;
mod test_kernel;
mod yaml_mongodb_extension_test;
