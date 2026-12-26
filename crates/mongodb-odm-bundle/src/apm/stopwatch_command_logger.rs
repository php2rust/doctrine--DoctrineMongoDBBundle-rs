//! Port of `Doctrine\Bundle\MongoDBBundle\APM\StopwatchCommandLogger`: a
//! logger that times each command with a stopwatch.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/APM/StopwatchCommandLogger.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::driver::monitoring::{
    CommandFailedEvent, CommandStartedEvent, CommandSubscriber, CommandSucceededEvent,
};
use symfony_stopwatch::Stopwatch;

use super::{CommandLoggerInterface, Registration};

/// `final class StopwatchCommandLogger implements CommandLoggerInterface`.
pub struct StopwatchCommandLogger {
    stopwatch: Option<Arc<Stopwatch>>,
    registration: Registration,
}

impl fmt::Debug for StopwatchCommandLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StopwatchCommandLogger")
            .field("registration", &self.registration)
            .finish_non_exhaustive()
    }
}

impl StopwatchCommandLogger {
    /// `StopwatchCommandLogger::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\APM\\StopwatchCommandLogger";

    /// `new StopwatchCommandLogger($stopwatch)`.
    pub fn new(stopwatch: Option<Arc<Stopwatch>>) -> Self {
        Self {
            stopwatch,
            registration: Registration::default(),
        }
    }
}

impl CommandLoggerInterface for StopwatchCommandLogger {
    fn register(&self) {
        if let Some(stopwatch) = &self.stopwatch {
            self.registration
                .register(|| Arc::new(Timer(Arc::clone(stopwatch))));
        }
    }

    fn unregister(&self) {
        self.registration.unregister();
    }
}

/// The stopwatch as the driver's subscriber.
struct Timer(Arc<Stopwatch>);

impl Timer {
    fn stop(&self, request_id: &str) -> Result<(), Thrown> {
        self.0
            .stop(&format!("mongodb_{request_id}"))
            .map(|_| ())
            .map_err(|e| Thrown::new("LogicException", e.to_string(), 0))
    }
}

impl CommandSubscriber for Timer {
    fn command_started(&self, event: &CommandStartedEvent) -> Result<(), Thrown> {
        self.0.start(
            &format!("mongodb_{}", event.request_id()),
            Some("doctrine_mongodb"),
        );
        Ok(())
    }

    fn command_succeeded(&self, event: &CommandSucceededEvent) -> Result<(), Thrown> {
        self.stop(&event.request_id())
    }

    fn command_failed(&self, event: &CommandFailedEvent) -> Result<(), Thrown> {
        self.stop(&event.request_id())
    }
}
