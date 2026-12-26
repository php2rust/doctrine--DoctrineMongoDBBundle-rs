//! Port of Doctrine\Bundle\MongoDBBundle\Command\GenerateHydratorsDoctrineODMCommand:
//! `doctrine:mongodb:generate:hydrators` runs the ODM's hydrator
//! generation, which writes no file (see the ODM port).
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/GenerateHydratorsDoctrineODMCommand.php

use php2rs_doctrine_mongodb_odm::tools::console::command::GenerateHydratorsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::input::input_option;
use symfony_console::output::output::OutputInterface;

use super::{add_dm_option, set_application_document_manager, string_option};

const HELP: &str = "The <info>doctrine:mongodb:generate:hydrators</info> command generates hydrator classes for your documents:

  <info>./app/console doctrine:mongodb:generate:hydrators</info>

You can specify the document manager you want to generate the hydrators for:

  <info>./app/console doctrine:mongodb:generate:hydrators --dm=name</info>";

/// `final class GenerateHydratorsDoctrineODMCommand extends GenerateHydratorsCommand`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct GenerateHydratorsDoctrineODMCommand {
    parent: GenerateHydratorsCommand,
}

impl GenerateHydratorsDoctrineODMCommand {
    /// `GenerateHydratorsDoctrineODMCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\GenerateHydratorsDoctrineODMCommand";

    /// `new GenerateHydratorsDoctrineODMCommand()`: the command with this
    /// handler.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }
}

impl CommandHandler for GenerateHydratorsDoctrineODMCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        self.parent.configure(command)?;

        command.set_name("doctrine:mongodb:generate:hydrators")?;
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
