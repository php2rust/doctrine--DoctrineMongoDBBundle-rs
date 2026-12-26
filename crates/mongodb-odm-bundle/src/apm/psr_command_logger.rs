//! Port of `Doctrine\Bundle\MongoDBBundle\APM\PSRCommandLogger`: a logger
//! that writes each command to a PSR-3 logger.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/APM/PSRCommandLogger.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{self, EncodeFailure};
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::driver::monitoring::{
    CommandStartedEvent, CommandSubscriber,
};
use psr_log::{Context, LoggerInterface};

use super::{CommandLoggerInterface, Registration};

/// `final class PSRCommandLogger implements CommandLoggerInterface`.
#[derive(Debug)]
pub struct PSRCommandLogger {
    log: Option<Log>,
    registration: Registration,
}

/// The logger and the prefix: what the driver's subscriber has.
#[derive(Clone)]
struct Log {
    logger: Arc<dyn LoggerInterface>,
    prefix: String,
}

impl fmt::Debug for Log {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Log")
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl PSRCommandLogger {
    /// `PSRCommandLogger::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\APM\\PSRCommandLogger";

    /// The default of `$prefix`.
    pub const PREFIX: &'static str = "MongoDB command: ";

    /// `new PSRCommandLogger($logger, $prefix)`.
    pub fn new(logger: Option<Arc<dyn LoggerInterface>>, prefix: &str) -> Self {
        Self {
            log: logger.map(|logger| Log {
                logger,
                prefix: prefix.to_owned(),
            }),
            registration: Registration::default(),
        }
    }
}

impl CommandLoggerInterface for PSRCommandLogger {
    fn register(&self) {
        if let Some(log) = &self.log {
            self.registration.register(|| Arc::new(log.clone()));
        }
    }

    fn unregister(&self) {
        self.registration.unregister();
    }
}

/// `json_encode($command)`: `false` is an empty string in `.`.
fn json_encode(command: &Value) -> Result<String, Thrown> {
    match json::encode(command, 0, 512) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(EncodeFailure::Thrown(thrown)) => Err(thrown),
        // Only with JSON_THROW_ON_ERROR.
        Err(EncodeFailure::Json { .. }) => Ok(String::new()),
    }
}

impl CommandSubscriber for Log {
    fn command_started(&self, event: &CommandStartedEvent) -> Result<(), Thrown> {
        let command = json_encode(&event.command()?)?;
        self.logger
            .debug(&format!("{}{command}", self.prefix), Context::new());
        Ok(())
    }
}
