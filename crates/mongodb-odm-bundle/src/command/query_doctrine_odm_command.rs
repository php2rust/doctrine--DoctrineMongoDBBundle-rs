//! Port of Doctrine\Bundle\MongoDBBundle\Command\QueryDoctrineODMCommand:
//! `doctrine:mongodb:query` executes a query and outputs the
//! results.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/QueryDoctrineODMCommand.php

use php2rs_doctrine_mongodb_odm::tools::console::command::query_command::QueryCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::input::input_option;
use symfony_console::output::output::OutputInterface;

use super::{add_dm_option, set_application_document_manager, string_option};

/// `final class QueryDoctrineODMCommand extends QueryCommand`
/// (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct QueryDoctrineODMCommand {
    parent: QueryCommand,
}

impl QueryDoctrineODMCommand {
    /// `QueryDoctrineODMCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\QueryDoctrineODMCommand";

    /// `new QueryDoctrineODMCommand()`: the command with this
    /// handler.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }
}

impl CommandHandler for QueryDoctrineODMCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        self.parent.configure(command)?;

        command.set_name("doctrine:mongodb:query")?;
        add_dm_option(command, input_option::VALUE_OPTIONAL)?;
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
