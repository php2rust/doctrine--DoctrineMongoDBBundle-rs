//! Port of `Doctrine\Bundle\MongoDBBundle\APM`: the command loggers and
//! their registry.
//!
//! The driver port gives the events of a command to the subscribers of the
//! thread that sends it, so a logger logs the commands of the thread that
//! registered it.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/APM/CommandLoggerRegistry.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry shares the loggers with the container (Arc), as PHP shares objects"
)]

mod psr_command_logger;
mod stopwatch_command_logger;

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_doctrine_mongodb_odm::apm::CommandLogger;
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::driver::monitoring::{
    Subscriber, add_subscriber, remove_subscriber,
};

pub use self::psr_command_logger::PSRCommandLogger;
pub use self::stopwatch_command_logger::StopwatchCommandLogger;

/// `Doctrine\ODM\MongoDB\APM\CommandLogger::class`.
pub const COMMAND_LOGGER: &str = "Doctrine\\ODM\\MongoDB\\APM\\CommandLogger";

/// `Doctrine\ODM\MongoDB\APM\CommandLoggerInterface`.
pub trait CommandLoggerInterface: Send + Sync {
    /// `register()`.
    fn register(&self);

    /// `unregister()`.
    fn unregister(&self);
}

impl CommandLoggerInterface for CommandLogger {
    fn register(&self) {
        Self::register(self);
    }

    fn unregister(&self) {
        Self::unregister(self);
    }
}

/// `$this->registered`: the subscriber that the driver has.
#[derive(Default)]
struct Registration(Mutex<Option<Subscriber>>);

impl fmt::Debug for Registration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Registration")
            .field(&self.state().is_some())
            .finish()
    }
}

impl Registration {
    #[expect(
        clippy::disallowed_methods,
        reason = "a panic in another thread leaves the data usable, as PHP has no poisoning"
    )]
    fn state(&self) -> MutexGuard<'_, Option<Subscriber>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `addSubscriber($this)`, unless it is registered.
    fn register(&self, subscriber: impl FnOnce() -> Subscriber) {
        let mut state = self.state();
        if state.is_some() {
            return;
        }
        let subscriber = subscriber();
        add_subscriber(Arc::clone(&subscriber));
        *state = Some(subscriber);
    }

    /// `removeSubscriber($this)`, if it is registered.
    fn unregister(&self) {
        let subscriber = self.state().take();
        if let Some(subscriber) = subscriber {
            remove_subscriber(&subscriber);
        }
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
