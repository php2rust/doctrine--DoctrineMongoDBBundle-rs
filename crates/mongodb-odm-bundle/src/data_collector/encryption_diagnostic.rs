//! Port of `Doctrine\Bundle\MongoDBBundle\DataCollector\EncryptionDiagnostic`.
//!
//! The extension is the driver port, which is always there and has no
//! `libmongocrypt`.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DataCollector/EncryptionDiagnostic.php

use std::env;
use std::path::Path;
use std::process::Command;

/// The version of ext-mongodb and of mongodb/mongodb that the ports have.
const MONGODB_VERSION: &str = "2.6.0";

/// What `getPhpExtensionInfo()` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's array has the two flags"
)]
pub struct PhpExtensionInfo {
    /// `extensionLoaded`.
    pub extension_loaded: bool,
    /// `extensionVersion`.
    pub extension_version: Option<String>,
    /// `extensionSupportsLibmongocrypt`.
    pub extension_supports_libmongocrypt: bool,
    /// `libraryVersion`.
    pub library_version: Option<String>,
}

/// What `getMongocryptdInfo()` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MongocryptdInfo {
    /// `mongocryptdPath`.
    pub mongocryptd_path: Option<String>,
    /// `mongocryptdVersion`.
    pub mongocryptd_version: Option<String>,
}

/// `class EncryptionDiagnostic` (`@internal`).
#[derive(Debug, Clone, Copy, Default)]
pub struct EncryptionDiagnostic;

impl EncryptionDiagnostic {
    /// `getPhpExtensionInfo()`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn get_php_extension_info(self) -> PhpExtensionInfo {
        PhpExtensionInfo {
            extension_loaded: true,
            extension_version: Some(MONGODB_VERSION.to_owned()),
            extension_supports_libmongocrypt: false,
            library_version: Some(MONGODB_VERSION.to_owned()),
        }
    }

    /// `getMongocryptdInfo()`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn get_mongocryptd_info(self) -> MongocryptdInfo {
        let mongocryptd_path = find_mongocryptd_path();
        MongocryptdInfo {
            mongocryptd_version: mongocryptd_path.as_deref().and_then(mongocryptd_version),
            mongocryptd_path,
        }
    }
}

/// `findMongocryptdPath()`.
fn find_mongocryptd_path() -> Option<String> {
    env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .map(|path| format!("{path}/mongocryptd"))
        .find(|path| Path::new(path).exists())
}

/// `getMongocryptdVersion($mongocryptdPath)`.
fn mongocryptd_version(mongocryptd_path: &str) -> Option<String> {
    let output = Command::new(mongocryptd_path)
        .arg("--version")
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(|line| line.trim().to_owned())
}
