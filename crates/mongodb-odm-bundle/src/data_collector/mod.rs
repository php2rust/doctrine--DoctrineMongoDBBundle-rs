//! Port of `Doctrine\Bundle\MongoDBBundle\DataCollector`: the profiler's
//! data collector, and the diagnostics of the connections and the
//! encryption.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the client is shared by the container and its services (Arc), as PHP shares objects"
)]

mod command_data_collector;
mod connection_diagnostic;
mod encryption_diagnostic;

pub use self::command_data_collector::CommandDataCollector;
pub use self::connection_diagnostic::{AutoEncryptionInfo, ConnectionDiagnostic, ServerInfo};
pub use self::encryption_diagnostic::{EncryptionDiagnostic, MongocryptdInfo, PhpExtensionInfo};
