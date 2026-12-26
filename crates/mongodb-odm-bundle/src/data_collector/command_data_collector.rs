//! Port of `Doctrine\Bundle\MongoDBBundle\DataCollector\CommandDataCollector`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DataCollector/CommandDataCollector.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, json, php_array};
use php2rs_doctrine_mongodb_odm::apm::{Command, CommandLogger};
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::bson::Document;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::{DataCollector, DataCollectorInterface};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::template_getters;

/// `final class CommandDataCollector extends DataCollector` (`@internal`).
#[derive(Debug, Clone)]
pub struct CommandDataCollector {
    base: DataCollector,
    command_logger: CommandLogger,
}

/// The entry of a command.
fn entry(command: &Command) -> Result<Value, Thrown> {
    let value = command.get_command()?;
    let document = Document::from_php(&value)?;
    let database = match &value {
        Value::Object(object) => object.properties().get(&Key::from("$db")).cloned(),
        Value::Array(array) => array.get(&Key::from("$db")).cloned(),
        _ => None,
    };
    Ok(Value::from(php_array![
        "database" => database.unwrap_or_else(|| Value::from("")),
        "command" => json::decode_object(document.to_canonical_extended_json().as_bytes(), 512, false)
            .unwrap_or_default(),
        "durationMicros" => command.get_duration_micros()
    ]))
}

impl CommandDataCollector {
    /// `CommandDataCollector::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\DataCollector\\CommandDataCollector";

    /// `new CommandDataCollector($commandLogger)`.
    pub fn new(command_logger: CommandLogger) -> Self {
        Self {
            base: DataCollector::new(),
            command_logger,
        }
    }

    /// `$this->data[$name]`.
    fn data(&self, name: &str) -> Value {
        self.base
            .data
            .as_array()
            .and_then(|data| data.get(&Key::from(name)))
            .cloned()
            .unwrap_or_default()
    }

    fn int(&self, name: &str) -> i64 {
        match self.data(name) {
            Value::Int(value) => value,
            _ => 0,
        }
    }

    /// `getCommandCount()`.
    pub fn get_command_count(&self) -> i64 {
        self.int("num_commands")
    }

    /// `getTime()`.
    pub fn get_time(&self) -> i64 {
        self.int("time")
    }

    /// `getCommands()`.
    pub fn get_commands(&self) -> PhpArray {
        match self.data("commands") {
            Value::Array(commands) => commands,
            _ => PhpArray::new(),
        }
    }
}

impl DataCollectorInterface for CommandDataCollector {
    /// A command that has no PHP value is not in the list: `collect()`
    /// cannot throw here.
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        let commands = self.command_logger.get_all();
        let count = i64::try_from(commands.len()).unwrap_or(i64::MAX);
        let time: i64 = commands.iter().map(Command::get_duration_micros).sum();
        let entries = commands.iter().filter_map(|command| entry(command).ok());
        self.base.data = Value::from(php_array![
            "num_commands" => count,
            "commands" => PhpArray::list(entries),
            "time" => time
        ]);
    }

    fn get_name(&self) -> String {
        "mongodb".to_owned()
    }

    fn reset(&mut self) {
        self.command_logger.clear();
        self.base.data = Value::from(php_array![
            "num_commands" => 0,
            "commands" => PhpArray::new()
        ]);
    }
}

impl ProfiledCollector for CommandDataCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    template_getters! { self, _arguments;
        "getCommandCount" => Value::Int(self.get_command_count()),
        "getTime" => Value::Int(self.get_time()),
        "getCommands" => Value::Array(self.get_commands()),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
