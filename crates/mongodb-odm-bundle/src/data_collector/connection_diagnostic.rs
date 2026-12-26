//! Port of `Doctrine\Bundle\MongoDBBundle\DataCollector\ConnectionDiagnostic`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DataCollector/ConnectionDiagnostic.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::version::version_compare_op;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use php2rs_mongodb_mongodb::Client;
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::driver::{Command, ReadPreference, Server};

const CLIENT_ENCRYPTION_OPTION_NAMES: [&str; 4] = [
    "keyVaultClient",
    "keyVaultNamespace",
    "kmsProviders",
    "tlsOptions",
];

/// What `getAutoEncryptionInfo()` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoEncryptionInfo {
    /// `autoEncryptionEnabled`.
    pub auto_encryption_enabled: bool,
    /// `keyVaultNamespace`.
    pub key_vault_namespace: String,
    /// `keyCount`.
    pub key_count: i64,
}

/// What `getServerInfo()` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's array has the two flags"
)]
pub struct ServerInfo {
    /// `topologyName`.
    pub topology_name: &'static str,
    /// `topologySupported`.
    pub topology_supported: bool,
    /// `version`.
    pub version: Option<String>,
    /// `versionSupported`.
    pub version_supported: bool,
}

/// `class ConnectionDiagnostic` (`@internal`).
#[derive(Debug, Clone)]
pub struct ConnectionDiagnostic {
    client: Arc<Client>,
    driver_options: PhpArray,
}

/// `(string) $value`, lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$value->$name`.
fn property(value: &Value, name: &str) -> Option<Value> {
    let name = Key::from(name);
    match value {
        Value::Object(object) => object.properties().get(&name).cloned(),
        Value::Array(array) => array.get(&name).cloned(),
        _ => None,
    }
    .filter(|value| !value.is_null())
}

impl ConnectionDiagnostic {
    /// `ConnectionDiagnostic::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\DataCollector\\ConnectionDiagnostic";

    /// `new ConnectionDiagnostic($client, $driverOptions)`.
    pub const fn new(client: Arc<Client>, driver_options: PhpArray) -> Self {
        Self {
            client,
            driver_options,
        }
    }

    fn auto_encryption(&self) -> Option<&Value> {
        self.driver_options
            .get(&Key::from("autoEncryption"))
            .filter(|value| !value.is_null())
    }

    /// `getAutoEncryptionInfo()`: the auto encryption configured for the
    /// client, and an indication of whether the configuration is valid.
    ///
    /// # Errors
    ///
    /// The driver port has no client-side encryption: the driver's error
    /// for a configuration with auto encryption.
    pub fn get_auto_encryption_info(&self) -> Result<Option<AutoEncryptionInfo>, Thrown> {
        let Some(auto_encryption) = self.auto_encryption() else {
            return Ok(None);
        };
        let empty = PhpArray::new();
        let auto_encryption = auto_encryption.as_array().unwrap_or(&empty);

        let client_encryption_opts: PhpArray = auto_encryption
            .iter()
            .filter(|(key, _)| {
                CLIENT_ENCRYPTION_OPTION_NAMES
                    .iter()
                    .any(|name| **key == Key::from(*name))
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        self.client
            .create_client_encryption(&client_encryption_opts)?;
        let key_vault_namespace = auto_encryption
            .get(&Key::from("keyVaultNamespace"))
            .map_or_default(string);
        // `$clientEncryption->getKeys()`: the documents of the key vault.
        let (database, collection) = key_vault_namespace.split_once('.').unwrap_or_default();
        let key_count = self
            .client
            .get_collection(database, collection, &PhpArray::new())?
            .count_documents(&Value::Array(PhpArray::new()), &PhpArray::new())?;

        Ok(Some(AutoEncryptionInfo {
            auto_encryption_enabled: true,
            key_vault_namespace,
            key_count,
        }))
    }

    /// `getServerInfo()`.
    ///
    /// # Errors
    ///
    /// When no server answers.
    pub fn get_server_info(&self) -> Result<ServerInfo, Thrown> {
        let read_preference = ReadPreference::new(ReadPreference::PRIMARY_PREFERRED)?;
        let server = self
            .client
            .manager()
            .select_server(Some(&read_preference))?;
        let command = Command::new(&Value::from(php_array!["buildInfo" => 1]), &PhpArray::new())?;
        let version = self
            .client
            .manager()
            .execute_command(
                "admin",
                &command,
                &php_array!["readPreference" => read_preference.object()],
            )?
            .to_array()?
            .first()
            .and_then(|build_info| property(build_info, "version"))
            .map(|version| string(&version));

        Ok(ServerInfo {
            topology_name: topology_type(&server),
            topology_supported: server.server_type() != Server::TYPE_STANDALONE,
            version_supported: version.as_deref().is_some_and(|version| {
                version_compare_op(version.as_bytes(), b"7.0.0", ">=").unwrap_or_default()
            }),
            version,
        })
    }

    /// `usesAutoEncryption()`.
    pub fn uses_auto_encryption(&self) -> bool {
        self.auto_encryption().is_some()
    }
}

/// `getTopologyType($server)`.
const fn topology_type(server: &Server) -> &'static str {
    match server.server_type() {
        Server::TYPE_STANDALONE => "Standalone",
        Server::TYPE_MONGOS => "Sharded Cluster",
        Server::TYPE_RS_PRIMARY | Server::TYPE_RS_SECONDARY | Server::TYPE_RS_ARBITER => {
            "Replica Set"
        }
        _ => "Unknown",
    }
}
