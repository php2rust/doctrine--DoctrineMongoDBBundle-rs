//! Port of `Doctrine\Bundle\MongoDBBundle\Command\Encryption\DiagnosticCommand`:
//! `doctrine:mongodb:encryption:diagnostic`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/Encryption/DiagnosticCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::exception as mongodb_exception;
use symfony_console::command::command::{Command, CommandHandler, INVALID, SUCCESS};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{self, Shortcut};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::service_locator::ServiceLocator;

use crate::command::{array_option, error};
use crate::container::thrown;
use crate::data_collector::{ConnectionDiagnostic, EncryptionDiagnostic};
use crate::services::ServiceObject;

/// `MongoDB\Driver\Exception\RuntimeException::class`.
const RUNTIME_EXCEPTION: &str = "MongoDB\\Driver\\Exception\\RuntimeException";

/// `final class DiagnosticCommand extends Command` (`@internal`).
pub struct DiagnosticCommand {
    diagnostics: Arc<ServiceLocator>,
    encryption_diagnostic: EncryptionDiagnostic,
}

const fn yes_no(value: bool) -> &'static str {
    if value { "Yes" } else { "No" }
}

/// `$value ?: '[unknown]'`.
fn or_unknown(value: Option<&str>) -> &str {
    value
        .filter(|value| !value.is_empty() && *value != "0")
        .unwrap_or("[unknown]")
}

/// `getConnectionNames()`.
fn connection_names(diagnostics: &ServiceLocator) -> Vec<String> {
    diagnostics
        .get_provided_services()
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

impl DiagnosticCommand {
    /// `DiagnosticCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\Encryption\\DiagnosticCommand";

    /// `new DiagnosticCommand($diagnostics)`: the command with this
    /// handler.
    ///
    /// # Errors
    ///
    /// The errors of the command's `configure()`.
    pub fn command(diagnostics: Arc<ServiceLocator>) -> Result<Command> {
        Command::with_handler(
            Self {
                diagnostics,
                encryption_diagnostic: EncryptionDiagnostic,
            },
            None,
        )
    }

    /// Whether the driver supports auto-encryption.
    fn print_and_check_extension_info(&self, io: &mut SymfonyStyle<'_>) -> Result<bool> {
        io.text(&["<info>PHP Environment</info>"])?;
        let php_info = self.encryption_diagnostic.get_php_extension_info();
        io.listing(&[
            &format!(
                "MongoDB extension loaded: {}",
                yes_no(php_info.extension_loaded)
            ),
            &format!(
                "MongoDB extension version: {}",
                or_unknown(php_info.extension_version.as_deref())
            ),
            &format!(
                "MongoDB extension supports libmongocrypt: {}",
                yes_no(php_info.extension_supports_libmongocrypt)
            ),
            &format!(
                "MongoDB library version: {}",
                or_unknown(php_info.library_version.as_deref())
            ),
        ])?;

        let extension_ok = php_info.extension_loaded && php_info.extension_supports_libmongocrypt;

        if !extension_ok {
            io.warning(&[
                "At least one extension requirement is not met. Encryption may not work.",
            ])?;
        }

        Ok(extension_ok)
    }

    fn print_mongocryptd_info(&self, io: &mut SymfonyStyle<'_>) -> Result<()> {
        io.text(&["<info>mongocryptd information</info>"])?;
        let mongocryptd_info = self.encryption_diagnostic.get_mongocryptd_info();

        let Some(path) = &mongocryptd_info.mongocryptd_path else {
            return io.listing(&["mongocryptd: not found"]);
        };
        io.listing(&[
            &format!("mongocryptd path: {path}"),
            &format!(
                "mongocryptd version: {}",
                or_unknown(mongocryptd_info.mongocryptd_version.as_deref())
            ),
        ])
    }
}

/// Whether the server is compatible with the auto-encryption
/// configuration.
fn print_and_check_connection_diagnostic(
    name: &str,
    diagnostic: &ConnectionDiagnostic,
    io: &mut SymfonyStyle<'_>,
) -> Result<bool> {
    io.section(&format!("Connection: {name}"))?;

    if !print_auto_encryption_configuration(io, diagnostic)? {
        return Ok(true);
    }

    print_and_check_server_info(io, diagnostic)
}

/// Whether the server supports auto-encryption.
fn print_and_check_server_info(
    io: &mut SymfonyStyle<'_>,
    diagnostic: &ConnectionDiagnostic,
) -> Result<bool> {
    io.text(&["<info>Server Information</info>"])?;
    let server_info = diagnostic.get_server_info().map_err(ConsoleError::Thrown)?;

    io.listing(&[
        &format!(
            "Server Version: {}",
            server_info.version.as_deref().unwrap_or("[unknown]")
        ),
        &format!("Topology: {}", server_info.topology_name),
    ])?;

    if !server_info.version_supported {
        io.warning(&["This server version does not support encryption."])?;
    }

    if !server_info.topology_supported {
        io.warning(&["This topology does not support encryption."])?;
    }

    Ok(server_info.version_supported && server_info.topology_supported)
}

/// Whether the connection uses auto encryption.
fn print_auto_encryption_configuration(
    io: &mut SymfonyStyle<'_>,
    diagnostic: &ConnectionDiagnostic,
) -> Result<bool> {
    io.text(&["<info>Auto Encryption Configuration</info>"])?;
    if !diagnostic.uses_auto_encryption() {
        io.text(&["Auto encryption is not enabled for this connection."])?;

        return Ok(false);
    }

    match diagnostic.get_auto_encryption_info() {
        Ok(info) => {
            let enabled = info
                .as_ref()
                .is_some_and(|info| info.auto_encryption_enabled);
            let info = info.as_ref();
            io.listing(&[
                &format!("Auto Encryption Enabled: {}", yes_no(enabled)),
                &format!(
                    "Key Vault Namespace: {}",
                    info.map_or("", |info| &info.key_vault_namespace)
                ),
                &format!("Key Count: {}", info.map_or(0, |info| info.key_count)),
            ])?;
        }
        Err(e) if mongodb_exception::is_a(&e.class, RUNTIME_EXCEPTION) => {
            // We typically get an error when mongocryptd is not running or not reachable.
            io.error(&[&format!(
                "Failed to retrieve auto encryption information: {}",
                e.message.to_string_lossy()
            )])?;
        }
        Err(e) => return Err(ConsoleError::Thrown(e)),
    }

    Ok(true)
}

impl CommandHandler for DiagnosticCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let diagnostics = Arc::clone(&self.diagnostics);
        command
            .set_name("doctrine:mongodb:encryption:diagnostic")?
            .set_description("Diagnose MongoDB configuration and server capabilities for each connection.")
            .add_option(
                "connection",
                Shortcut::One("c"),
                Some(input_option::VALUE_REQUIRED | input_option::VALUE_IS_ARRAY),
                "The name of the connection to diagnose. If not specified, all connections will be diagnosed.",
                Value::Array(PhpArray::new()),
                SuggestedValues::Closure(Arc::new(move |_, _| {
                    Value::Array(PhpArray::list(
                        connection_names(&diagnostics).into_iter().map(Value::from),
                    ))
                })),
            )?;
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
        let input = &*input;
        let mut io = SymfonyStyle::new(input, output)?;
        io.title("MongoDB Encryption Diagnostics")?;

        let known = connection_names(&self.diagnostics);
        let mut names = array_option(input, "connection")?;
        if names.is_empty() {
            names.clone_from(&known);
        } else if names.iter().any(|name| !known.contains(name)) {
            io.error(&[&format!(
                "One or more specified connections do not exist. Available connections: {}",
                known.join(", ")
            )])?;

            return Ok(INVALID);
        }

        let mut config_ok = self.print_and_check_extension_info(&mut io)?;
        self.print_mongocryptd_info(&mut io)?;

        for name in names {
            let service = self
                .diagnostics
                .get(&name)
                .map_err(|e| ConsoleError::Thrown(thrown(&e)))?;
            let diagnostic = ServiceObject::<ConnectionDiagnostic>::of(&service).ok_or_else(|| {
                error(
                    "TypeError",
                    &format!(
                        "{}::printAndCheckConnectionDiagnostic(): Argument #2 ($diagnostic) must be of type {}, {} given",
                        Self::CLASS,
                        ConnectionDiagnostic::CLASS,
                        service.debug_type()
                    ),
                )
            })?;
            config_ok =
                print_and_check_connection_diagnostic(&name, &diagnostic, &mut io)? && config_ok;
        }

        if config_ok {
            io.success(&["System looks ok for encryption support."])?;
        } else {
            io.warning(&["Not all requirements for encryption support are met. Please check the diagnostics above."])?;
        }

        Ok(SUCCESS)
    }
}
