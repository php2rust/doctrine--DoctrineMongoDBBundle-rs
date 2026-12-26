//! Port of `Doctrine\Bundle\MongoDBBundle\Command`: the console commands;
//! many run the ODM's commands on a document manager of the registry.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/DoctrineODMCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "a command's helpers and the container are shared objects (Arc)"
)]

pub mod clear_metadata_cache_doctrine_odm_command;
pub mod create_schema_doctrine_odm_command;
pub mod drop_schema_doctrine_odm_command;
pub mod encryption;
pub mod generate_hydrators_doctrine_odm_command;
pub mod generate_proxies_doctrine_odm_command;
pub mod info_doctrine_odm_command;
pub mod load_data_fixtures_doctrine_odm_command;
pub mod query_doctrine_odm_command;
pub mod shard_doctrine_odm_command;
pub mod update_schema_doctrine_odm_command;

use std::sync::Arc;

pub use clear_metadata_cache_doctrine_odm_command::ClearMetadataCacheDoctrineODMCommand;
pub use create_schema_doctrine_odm_command::CreateSchemaDoctrineODMCommand;
pub use drop_schema_doctrine_odm_command::DropSchemaDoctrineODMCommand;
pub use generate_hydrators_doctrine_odm_command::GenerateHydratorsDoctrineODMCommand;
pub use generate_proxies_doctrine_odm_command::GenerateProxiesDoctrineODMCommand;
pub use info_doctrine_odm_command::InfoDoctrineODMCommand;
pub use load_data_fixtures_doctrine_odm_command::LoadDataFixturesDoctrineODMCommand;
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_mongodb_odm::DocumentManager;
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_mongodb_odm::tools::console::helper::DocumentManagerHelper;
use php2rs_doctrine_persistence::ManagerRegistry;
pub use query_doctrine_odm_command::QueryDoctrineODMCommand;
pub use shard_doctrine_odm_command::ShardDoctrineODMCommand;
use symfony_console::command::command::Command;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::helper_set::HelperSet;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::Shortcut;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_framework_bundle::console::application::kernel_of;
pub use update_schema_doctrine_odm_command::UpdateSchemaDoctrineODMCommand;

use crate::container::thrown;

/// `->addOption('dm', null, $mode, ...)`.
fn add_dm_option(command: &mut Command, mode: i64) -> Result<()> {
    command.add_option(
        "dm",
        Shortcut::None,
        Some(mode),
        "The document manager to use for this command.",
        Value::Null,
        SuggestedValues::None,
    )?;
    Ok(())
}

fn error(class: &str, message: &str) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(class, message, 0))
}

/// `(string) $value`, lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// An option with a value, or `null`.
fn string_option(input: &Input, name: &str) -> Result<Option<String>> {
    let value = input.get_option(name)?;
    Ok((!value.is_null()).then(|| string(&value)))
}

/// An option of `InputOption::VALUE_IS_ARRAY`.
fn array_option(input: &Input, name: &str) -> Result<Vec<String>> {
    let value = input.get_option(name)?;
    Ok(value
        .as_array()
        .map_or_default(|values| values.values().map(string).collect()))
}

/// `$registry->getManager($name)`, a document manager.
fn document_manager(
    registry: &dyn ManagerRegistry,
    name: Option<&str>,
) -> Result<Arc<DocumentManager>> {
    let manager = registry.get_manager(name).map_err(ConsoleError::Thrown)?;
    document_manager_of(manager).ok_or_else(|| {
        error(
            "AssertionError",
            "assert($documentManager instanceof DocumentManager)",
        )
    })
}

/// `DoctrineODMCommand::setApplicationDocumentManager($this->getApplication(),
/// $dmName)`: the document manager of that name (the default one without
/// a name) becomes the `dm` helper.
///
/// PHP changes the application's helper set, which the command shares;
/// here the command gets a copy with the helper.
///
/// # Errors
///
/// The command is not in the application of a kernel, or the registry has
/// no such document manager.
pub fn set_application_document_manager(
    command: &mut Command,
    dm_name: Option<&str>,
) -> Result<()> {
    let kernel = command
        .get_application()
        .and_then(|application| kernel_of(&application.application()))
        .ok_or_else(|| {
            error(
                "TypeError",
                "Doctrine\\Bundle\\MongoDBBundle\\Command\\DoctrineODMCommand::setApplicationDocumentManager(): Argument #1 ($application) must be of type Symfony\\Bundle\\FrameworkBundle\\Console\\Application",
            )
        })?;
    let registry = kernel
        .get_container()
        .and_then(|container| container.get("doctrine_mongodb", InvalidBehavior::Exception))
        .map_err(|e| ConsoleError::Thrown(thrown(&e)))?
        .as_ref()
        .and_then(ManagerRegistryObject::of)
        .ok_or_else(|| {
            error(
                "Error",
                "The \"doctrine_mongodb\" service is not a manager registry",
            )
        })?;
    let dm = document_manager(&*registry, dm_name)?;

    let mut helper_set = command
        .get_helper_set()
        .map_or_else(HelperSet::default, |helper_set| (**helper_set).clone());
    helper_set.set(Arc::new(DocumentManagerHelper::new(dm)), Some("dm"));
    command.set_helper_set(Arc::new(helper_set));
    Ok(())
}
