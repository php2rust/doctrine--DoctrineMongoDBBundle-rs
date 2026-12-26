//! Port of Doctrine\Bundle\MongoDBBundle\Command\UpdateSchemaDoctrineODMCommand:
//! `doctrine:mongodb:schema:update` updates the database schema for a set
//! of classes based on their mappings.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/UpdateSchemaDoctrineODMCommand.php

use php2rs_doctrine_mongodb_odm::tools::console::command::schema::UpdateCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::input::input_option;
use symfony_console::output::output::OutputInterface;

use super::{add_dm_option, set_application_document_manager, string_option};

const HELP: &str = "The <info>doctrine:mongodb:schema:update</info> command updates the default document manager's schema:

  <info>./app/console doctrine:mongodb:schema:update</info>

You can also optionally specify the name of a document manager to update the schema for:

  <info>./app/console doctrine:mongodb:schema:update --dm=default</info>";

/// `final class UpdateSchemaDoctrineODMCommand extends UpdateCommand`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct UpdateSchemaDoctrineODMCommand {
    parent: UpdateCommand,
}

impl UpdateSchemaDoctrineODMCommand {
    /// `UpdateSchemaDoctrineODMCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\UpdateSchemaDoctrineODMCommand";

    /// `new UpdateSchemaDoctrineODMCommand()`: the command with this
    /// handler.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }
}

impl CommandHandler for UpdateSchemaDoctrineODMCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        self.parent.configure(command)?;

        command.set_name("doctrine:mongodb:schema:update")?;
        add_dm_option(command, input_option::VALUE_REQUIRED)?;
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
