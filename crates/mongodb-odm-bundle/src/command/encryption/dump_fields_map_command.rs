//! Port of `Doctrine\Bundle\MongoDBBundle\Command\Encryption\DumpFieldsMapCommand`:
//! `doctrine:mongodb:encryption:dump-fields-map`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/Encryption/DumpFieldsMapCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    self, EncodeFailure, JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_doctrine_mongodb_odm::DocumentManager;
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_persistence::ManagerRegistry;
use php2rs_doctrine_persistence::mapping::AbstractClassMetadataFactory;
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::bson::Document;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{self, Shortcut};
use symfony_console::output::output::{OutputInterface, VERBOSITY_QUIET};
use symfony_console::php::var_export;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_yaml::{Dumper, Flags};

use crate::command::{error, string_option};

/// `final class DumpFieldsMapCommand extends Command` (`@internal`).
pub struct DumpFieldsMapCommand {
    registry: Arc<dyn ManagerRegistry>,
}

impl DumpFieldsMapCommand {
    /// `DumpFieldsMapCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\Encryption\\DumpFieldsMapCommand";

    /// `new DumpFieldsMapCommand($registry)`: the command with this
    /// handler.
    ///
    /// # Errors
    ///
    /// The errors of the command's `configure()`.
    pub fn command(registry: Arc<dyn ManagerRegistry>) -> Result<Command> {
        Command::with_handler(Self { registry }, None)
    }
}

/// `$value[$name]` of an array or an object of the server.
fn item(value: &Value, name: &str) -> Option<Value> {
    let name = Key::from(name);
    match value {
        Value::Array(array) => array.get(&name).cloned(),
        Value::Object(object) => object.properties().get(&name).cloned(),
        _ => None,
    }
    .filter(|value| !value.is_null())
}

/// The encrypted fields of the collections of the manager, by namespace.
fn encrypted_fields_map(dm: &Arc<DocumentManager>) -> Result<PhpArray> {
    let mut map = PhpArray::new();
    let metadatas = dm
        .get_metadata_factory()
        .get_all_metadata()
        .map_err(ConsoleError::Thrown)?;
    for metadata in metadatas {
        let database = dm
            .get_document_database(metadata.name())
            .map_err(ConsoleError::Thrown)?;
        let (collection, db) = (metadata.get_collection(), metadata.get_database());
        let infos = database
            .list_collections(&php_array![
                "filter" => php_array!["name" => collection.as_str()]
            ])
            .map_err(ConsoleError::Thrown)?;
        for info in infos {
            let options = Value::Array(info.options());
            let Some(encrypted_fields) = item(&options, "encryptedFields").filter(Value::is_truthy)
            else {
                continue;
            };
            let fields = item(&encrypted_fields, "fields").unwrap_or_default();
            map.insert(
                namespace(db.as_deref(), database.database_name(), &collection).as_str(),
                // Keep only the "fields" key and ignore "escCollection" and "ecocCollection"
                Value::from(php_array!["fields" => typed_fields(fields)?]),
            );
        }
    }
    Ok(map)
}

/// `getDocumentNamespace($metadata, $defaultDb)`.
fn namespace(db: Option<&str>, default_db: &str, collection: &str) -> String {
    let db = [db.unwrap_or_default(), default_db]
        .into_iter()
        .find(|db| !db.is_empty() && *db != "0")
        .unwrap_or("doctrine");
    format!("{db}.{collection}")
}

/// The fields as extended JSON.
///
/// The min/max query options must have the same type as the field, but the
/// driver always converts to "int" or "float" when the value fits in the
/// range.
fn typed_fields(fields: Value) -> Result<PhpArray> {
    let document = Document::from_php(&Value::from(php_array!["fields" => fields]))
        .map_err(ConsoleError::Thrown)?;
    let decoded = json::decode_assoc(document.to_canonical_extended_json().as_bytes(), 512, true)
        .map_err(|e| error("JsonException", e.message()))?;
    let Some(Value::Array(fields)) = item(&decoded, "fields") else {
        return Ok(PhpArray::new());
    };
    Ok(fields
        .iter()
        .map(|(key, field)| (key.clone(), typed_field(field.clone())))
        .collect())
}

fn typed_field(field: Value) -> Value {
    let Value::Array(mut field) = field else {
        return field;
    };
    let types = match field
        .get(&Key::from("bsonType"))
        .and_then(Value::as_string)
        .and_then(PhpString::to_str)
    {
        Some("long") => ("$numberInt", "$numberLong"),
        Some("decimal") => ("$numberDouble", "$numberDecimal"),
        _ => return Value::Array(field),
    };
    let Some(Value::Array(mut queries)) = field.get(&Key::from("queries")).cloned() else {
        return Value::Array(field);
    };
    for bound in ["min", "max"] {
        let value = queries
            .get(&Key::from(bound))
            .and_then(|value| item(value, types.0));
        if let Some(value) = value {
            queries.insert(bound, Value::from(php_array![types.1 => value]));
        }
    }
    field.insert("queries", Value::Array(queries));
    Value::Array(field)
}

/// The map in the output format; `None` for an unknown one.
fn dump(map: &Value, format: &str) -> Result<Option<String>> {
    Ok(Some(match format {
        "yaml" => Dumper::new(4)
            .map_err(|e| error("InvalidArgumentException", &e.to_string()))?
            .dump(map, 3, 0, Flags::NONE)
            .map_err(|e| error("InvalidArgumentException", &e.to_string()))?
            .to_string_lossy()
            .into_owned(),
        "php" => var_export(map),
        "json" => {
            let flags = JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE;
            json::encode(map, flags | json::JSON_THROW_ON_ERROR, 512)
                .map_err(|e| match e {
                    EncodeFailure::Thrown(thrown) => ConsoleError::Thrown(thrown),
                    EncodeFailure::Json { error: e, .. } => error("JsonException", e.message()),
                })?
                .json
                .unwrap_or_default()
        }
        _ => return Ok(None),
    }))
}

impl CommandHandler for DumpFieldsMapCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .set_name("doctrine:mongodb:encryption:dump-fields-map")?
            .set_description(
                "Dumps the encrypted fields map for all documents in the configured connections.",
            )
            .add_option(
                "format",
                Shortcut::One("f"),
                Some(input_option::VALUE_REQUIRED),
                "The output format for the encrypted fields map (yaml, json, php)",
                Value::from("yaml"),
                SuggestedValues::list(["yaml", "php", "json"]),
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
        let format = string_option(input, "format")?.unwrap_or_default();

        for (name, manager) in self.registry.get_managers().map_err(ConsoleError::Thrown)? {
            let document_manager = document_manager_of(manager).ok_or_else(|| {
                error(
                    "AssertionError",
                    "assert($documentManager instanceof DocumentManager)",
                )
            })?;
            let map = encrypted_fields_map(&document_manager)?;
            if map.is_empty() {
                continue;
            }

            SymfonyStyle::new(input, output)?.section(&format!(
                "Dumping encrypted fields map for document manager \"{name}\""
            ))?;
            let Some(content) = dump(&Value::Array(map), &format)? else {
                SymfonyStyle::new(input, output)?
                    .error(&[&format!("Unknown format \"{format}\"")])?;

                return Ok(FAILURE);
            };

            output.write_messages(&[&content], true, VERBOSITY_QUIET)?;
        }

        Ok(SUCCESS)
    }
}
