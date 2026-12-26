//! Port of `Doctrine\Bundle\MongoDBBundle\Mapping\Driver\XmlDriver`: the
//! ODM's simplified XML driver with another file extension.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Mapping/Driver/XmlDriver.php

use php2rs_compatibility_tools::value::Thrown;
use php2rs_doctrine_mongodb_odm::mapping::xml_driver::XmlDriver as BaseXmlDriver;
use php2rs_doctrine_persistence::mapping::driver::FileDriver;

/// `class XmlDriver extends BaseXmlDriver`: its constructor.
#[derive(Debug, Clone, Copy)]
pub struct XmlDriver;

impl XmlDriver {
    /// `XmlDriver::class`.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\Mapping\\Driver\\XmlDriver";

    /// `XmlDriver::DEFAULT_FILE_EXTENSION`.
    pub const DEFAULT_FILE_EXTENSION: &'static str = ".mongodb.xml";

    /// `new XmlDriver($prefixes, $fileExtension)`: the driver over the
    /// directories and their namespaces.
    ///
    /// # Errors
    ///
    /// The locator refuses the prefixes.
    pub fn create(
        prefixes: &[(String, String)],
        file_extension: &str,
    ) -> Result<FileDriver<BaseXmlDriver>, Thrown> {
        BaseXmlDriver::simplified(prefixes, file_extension)
    }
}
