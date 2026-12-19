//! Port of `Doctrine\Bundle\MongoDBBundle\Command`: the schema commands,
//! which run the ODM's commands on a document manager of the registry.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/DoctrineODMCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "a command's helpers and the container are shared objects (Arc)"
)]

pub mod create_schema_doctrine_odm_command;
pub mod drop_schema_doctrine_odm_command;

use std::sync::Arc;

pub use create_schema_doctrine_odm_command::CreateSchemaDoctrineODMCommand;
pub use drop_schema_doctrine_odm_command::DropSchemaDoctrineODMCommand;
use php_value::{Thrown, Value};
use php2rust_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rust_doctrine_mongodb_odm::tools::console::helper::DocumentManagerHelper;
use symfony_console::command::command::Command;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::helper_set::HelperSet;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{self, Shortcut};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_framework_bundle::console::application::kernel_of;

use crate::container::thrown;

/// `->addOption('dm', null, InputOption::VALUE_REQUIRED, ...)`.
fn add_dm_option(command: &mut Command) -> Result<()> {
    command.add_option(
        "dm",
        Shortcut::None,
        Some(input_option::VALUE_REQUIRED),
        "The document manager to use for this command.",
        Value::Null,
        SuggestedValues::None,
    )?;
    Ok(())
}

fn error(class: &str, message: &str) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(class, message, 0))
}

/// `DoctrineODMCommand::setApplicationDocumentManager($this->getApplication(),
/// $input->getOption('dm'))`: the document manager of that name becomes the
/// `dm` helper.
///
/// PHP changes the application's helper set, which the command shares;
/// here the command gets a copy with the helper.
pub fn set_application_document_manager(command: &mut Command, input: &Input) -> Result<()> {
    let dm_name = match input.get_option("dm")? {
        Value::Null => None,
        name => name
            .to_php_string()
            .map(|name| name.to_string_lossy().into_owned()),
    };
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
    let dm = registry
        .get_manager(dm_name.as_deref())
        .map_err(ConsoleError::Thrown)?;
    let dm = document_manager_of(dm).ok_or_else(|| {
        error(
            "TypeError",
            "Doctrine\\ODM\\MongoDB\\Tools\\Console\\Helper\\DocumentManagerHelper::__construct(): Argument #1 ($dm) must be of type Doctrine\\ODM\\MongoDB\\DocumentManager",
        )
    })?;

    let mut helper_set = command
        .get_helper_set()
        .map_or_else(HelperSet::default, |helper_set| (**helper_set).clone());
    helper_set.set(Arc::new(DocumentManagerHelper::new(dm)), Some("dm"));
    command.set_helper_set(Arc::new(helper_set));
    Ok(())
}
