//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\Compiler:
//! the bundle's compiler passes.
//!
//! Upstream: none

pub mod create_hydrator_directory_pass;
pub mod create_proxy_directory_pass;
pub mod doctrine_mongodb_mappings_pass;
pub mod fixtures_compiler_pass;
pub mod service_repository_compiler_pass;

use std::fs;
use std::path::Path;

pub use create_hydrator_directory_pass::CreateHydratorDirectoryPass;
pub use create_proxy_directory_pass::CreateProxyDirectoryPass;
pub use doctrine_mongodb_mappings_pass::{DoctrineMongoDBMappingsPass, MappedNamespace};
pub use fixtures_compiler_pass::FixturesCompilerPass;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::path::dirname_str;
pub use service_repository_compiler_pass::ServiceRepositoryCompilerPass;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};

/// What `CreateProxyDirectoryPass` and `CreateHydratorDirectoryPass` do:
/// creates the directory of the parameter `directory`, unless `generate`
/// is off. `kind` is the name in the error messages.
fn create_directory(
    container: &ContainerBuilder,
    directory: &str,
    generate: &str,
    kind: &str,
) -> Result<()> {
    if !container.has_parameter(directory) {
        return Ok(());
    }

    // Don't do anything if the classes are not generated
    if !container.get_parameter(generate)?.is_truthy() {
        return Ok(());
    }

    let cache_dir = string(&container.get_parameter(directory)?);
    let path = Path::new(&cache_dir);
    let message = if path.is_dir() {
        if !fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly()) {
            return Ok(());
        }
        format!("Unable to write in the Doctrine {kind} directory ({cache_dir})")
    } else {
        if fs::create_dir_all(path).is_ok() || path.is_dir() {
            return Ok(());
        }
        format!(
            "Unable to create the Doctrine {kind} directory ({})",
            dirname_str(&cache_dir)
        )
    };
    Err(Error::new(
        ErrorKind::Other("RuntimeException".to_owned()),
        message,
    ))
}

/// The string of a value (`(string)`), lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}
