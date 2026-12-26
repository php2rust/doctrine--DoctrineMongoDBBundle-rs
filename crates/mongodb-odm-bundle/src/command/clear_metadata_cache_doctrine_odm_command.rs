//! Port of Doctrine\Bundle\MongoDBBundle\Command\ClearMetadataCacheDoctrineODMCommand:
//! `doctrine:mongodb:cache:clear-metadata` clears the metadata cache
//! of a document manager.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/ClearMetadataCacheDoctrineODMCommand.php

use php2rs_doctrine_mongodb_odm::tools::console::command::clear_cache::MetadataCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::input::input_option;
use symfony_console::output::output::OutputInterface;

use super::{add_dm_option, set_application_document_manager, string_option};

const HELP: &str = "The <info>doctrine:mongodb:cache:clear-metadata</info> command clears all metadata cache for the default document manager:

  <info>./app/console doctrine:mongodb:cache:clear-metadata</info>

You can also optionally specify the <comment>--dm</comment> option to specify which document manager to clear the cache for:

  <info>./app/console doctrine:mongodb:cache:clear-metadata --dm=default</info>";

/// `final class ClearMetadataCacheDoctrineODMCommand extends MetadataCommand`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ClearMetadataCacheDoctrineODMCommand {
    parent: MetadataCommand,
}

impl ClearMetadataCacheDoctrineODMCommand {
    /// `ClearMetadataCacheDoctrineODMCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\ClearMetadataCacheDoctrineODMCommand";

    /// `new ClearMetadataCacheDoctrineODMCommand()`: the command with this
    /// handler.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }
}

impl CommandHandler for ClearMetadataCacheDoctrineODMCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        self.parent.configure(command)?;

        command.set_name("doctrine:mongodb:cache:clear-metadata")?;
        command.set_description("Clear all metadata cache for a document manager.");
        add_dm_option(command, input_option::VALUE_OPTIONAL)?;
        command.set_help(HELP);
        Ok(())
    }

    fn overrides_execute(&self) -> bool {
        true
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        set_application_document_manager(command, string_option(input, "dm")?.as_deref())?;

        self.parent.execute(command, input, output)
    }
}
