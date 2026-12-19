//! Port of `Doctrine\Bundle\MongoDBBundle\APM`: the command loggers and
//! their registry.
//!
//! The MongoDB library port has no command monitoring
//! (`MongoDB\Driver\Monitoring\CommandSubscriber`): a logger can be
//! registered, and logs nothing.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/APM/CommandLoggerRegistry.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry shares the loggers with the container (Arc), as PHP shares objects"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// `Doctrine\ODM\MongoDB\APM\CommandLogger::class`.
pub const COMMAND_LOGGER: &str = "Doctrine\\ODM\\MongoDB\\APM\\CommandLogger";
/// `StopwatchCommandLogger::class`.
pub const STOPWATCH_COMMAND_LOGGER: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\APM\\StopwatchCommandLogger";
/// `PSRCommandLogger::class`.
pub const PSR_COMMAND_LOGGER: &str = "Doctrine\\Bundle\\MongoDBBundle\\APM\\PSRCommandLogger";

/// `Doctrine\ODM\MongoDB\APM\CommandLoggerInterface`.
pub trait CommandLoggerInterface: Send + Sync {
    /// `register()`.
    fn register(&self);

    /// `unregister()`.
    fn unregister(&self);
}

/// A command logger service: whether it is registered.
#[derive(Debug, Default)]
pub struct CommandLogger {
    registered: AtomicBool,
}

impl CommandLogger {
    /// Whether the logger is registered (`$this->registered`).
    pub fn is_registered(&self) -> bool {
        self.registered.load(Ordering::Relaxed)
    }
}

impl CommandLoggerInterface for CommandLogger {
    fn register(&self) {
        self.registered.store(true, Ordering::Relaxed);
    }

    fn unregister(&self) {
        self.registered.store(false, Ordering::Relaxed);
    }
}

/// `final class CommandLoggerRegistry`.
#[derive(Default)]
pub struct CommandLoggerRegistry {
    command_loggers: Vec<Arc<dyn CommandLoggerInterface>>,
}

impl CommandLoggerRegistry {
    /// `CommandLoggerRegistry::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\APM\\CommandLoggerRegistry";

    /// `new CommandLoggerRegistry($commandLoggers)`.
    pub fn new(command_loggers: Vec<Arc<dyn CommandLoggerInterface>>) -> Self {
        Self { command_loggers }
    }

    /// `register()`.
    pub fn register(&self) {
        for command_logger in &self.command_loggers {
            command_logger.register();
        }
    }

    /// `unregister()`.
    pub fn unregister(&self) {
        for command_logger in &self.command_loggers {
            command_logger.unregister();
        }
    }
}
