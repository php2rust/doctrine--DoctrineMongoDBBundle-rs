//! Port of Doctrine\Bundle\MongoDBBundle\Command\InfoDoctrineODMCommand:
//! `doctrine:mongodb:mapping:info` shows information about mapped
//! documents.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/InfoDoctrineODMCommand.php

use std::sync::Arc;

use php2rs_doctrine_persistence::ManagerRegistry;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::input::Input;
use symfony_console::input::input_option;
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};

use super::{add_dm_option, document_manager, error, string_option};

const HELP: &str = "The <info>doctrine:mongodb:mapping:info</info> shows basic information about which
documents exist and possibly if their mapping information contains errors or not.

  <info>./bin/console doctrine:mongodb:mapping:info</info>

If you are using multiple document managers you can pick your choice with the <info>--dm</info> option:

  <info>./bin/console doctrine:mongodb:mapping:info --dm=default</info>";

/// `final class InfoDoctrineODMCommand extends DoctrineODMCommand`
/// (`@internal`).
pub struct InfoDoctrineODMCommand {
    registry: Arc<dyn ManagerRegistry>,
}

impl InfoDoctrineODMCommand {
    /// `InfoDoctrineODMCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\InfoDoctrineODMCommand";

    /// `new InfoDoctrineODMCommand($registry)`: the command with this
    /// handler.
    ///
    /// # Errors
    ///
    /// The errors of the command's `configure()`.
    pub fn command(registry: Arc<dyn ManagerRegistry>) -> Result<Command> {
        Command::with_handler(Self { registry }, None)
    }
}

impl CommandHandler for InfoDoctrineODMCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_name("doctrine:mongodb:mapping:info")?;
        add_dm_option(command, input_option::VALUE_OPTIONAL)?;
        command
            .set_description("Show basic information about all mapped documents.")
            .set_help(HELP);
        Ok(())
    }

    fn overrides_execute(&self) -> bool {
        true
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let document_manager_name = if input.has_option("dm") {
            string_option(input, "dm")?
        } else {
            Some(self.registry.get_default_manager_name())
        };

        let document_manager = document_manager(&*self.registry, document_manager_name.as_deref())?;

        let document_class_names = document_manager
            .get_configuration()
            .get_metadata_driver_impl()
            .ok_or_else(|| {
                error(
                    "Error",
                    "Call to a member function getAllClassNames() on null",
                )
            })?
            .get_all_class_names()
            .map_err(ConsoleError::Thrown)?;

        if document_class_names.is_empty() {
            return Err(error(
                "Exception",
                "You do not have any mapped Doctrine MongoDB ODM documents for any of your bundles. \
                 Create a class inside the Document namespace of any of your bundles and provide \
                 mapping information for it with Attributes directly in the classes doc blocks \
                 or with XML in your bundles Resources/config/doctrine/metadata/mongodb directory.",
            ));
        }

        let mut write_line = |line: &str| output.write_messages(&[line], true, OUTPUT_NORMAL);
        write_line(&format!(
            "Found <info>{}</info> documents mapped in document manager <info>{}</info>:\n",
            document_class_names.len(),
            document_manager_name.unwrap_or_default()
        ))?;

        for document_class_name in document_class_names {
            match document_manager.get_class_metadata(&document_class_name) {
                Ok(_) => write_line(&format!("<info>[OK]</info>   {document_class_name}"))?,
                Err(e) => {
                    write_line(&format!("<error>[FAIL]</error> {document_class_name}"))?;
                    write_line(&format!(
                        "<comment>{}</comment>",
                        e.message.to_string_lossy()
                    ))?;
                    write_line("")?;
                }
            }
        }

        Ok(0)
    }
}
