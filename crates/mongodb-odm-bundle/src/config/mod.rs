//! `DoctrineMongoDBBundle`'s service files (`config/*.php`): each file is
//! embedded under [`CONFIG_DIR`] (see [`symfony_finder::embedded`]) and its
//! Rust port is what the `PhpFileLoader` that loads it runs.
//!
//! Upstream: none

mod cache_warmer;
mod command;
mod form;
mod logger;
mod messenger;
mod mongodb;
mod profiler;
mod validator;
mod value_resolver;

use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

/// `vendor/doctrine/mongodb-odm-bundle/config`, relative to the embedded
/// vendor directory.
pub const CONFIG_DIR: &str = "doctrine/mongodb-odm-bundle/config";

type Configure = fn(&ContainerConfigurator) -> Result<()>;

/// The service files and their ports.
const FILES: &[(&str, Configure)] = &[
    ("cache_warmer.php", cache_warmer::configure),
    ("command.php", command::configure),
    ("form.php", form::configure),
    ("logger.php", logger::configure),
    ("messenger.php", messenger::configure),
    ("mongodb.php", mongodb::configure),
    ("profiler.php", profiler::configure),
    ("validator.php", validator::configure),
    ("value_resolver.php", value_resolver::configure),
];

/// The service files, embedded, with their Rust ports: each file's URL
/// (`vendor://doctrine/mongodb-odm-bundle/config/<name>.php`) and the port,
/// for `PhpFileLoader::register()`.
pub fn php_files() -> Vec<(String, PhpFile)> {
    FILES
        .iter()
        .map(|&(name, configure)| {
            (
                embedded::embed(&format!("{CONFIG_DIR}/{name}"), b""),
                PhpFile::callable(ConfigCallable::new(move |arguments| {
                    configure(&arguments.configurator)
                })),
            )
        })
        .collect()
}
