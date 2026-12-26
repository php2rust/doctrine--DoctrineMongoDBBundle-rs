//! Port of Doctrine\Bundle\MongoDBBundle\DependencyInjection\Compiler\DoctrineMongoDBMappingsPass.
//!
//! The bridge's `RegisterMappingsPass` for the ODM's metadata drivers,
//! with which a bundle registers its mappings.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/DependencyInjection/Compiler/DoctrineMongoDBMappingsPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};
use symfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterMappingsPass;

/// `Doctrine\ODM\MongoDB\Mapping\Driver\AttributeDriver`.
const ATTRIBUTE_DRIVER: &str = "Doctrine\\ODM\\MongoDB\\Mapping\\Driver\\AttributeDriver";
/// `Doctrine\ODM\MongoDB\Mapping\Driver\XmlDriver`.
const XML_DRIVER: &str = "Doctrine\\ODM\\MongoDB\\Mapping\\Driver\\XmlDriver";
/// `Doctrine\Persistence\Mapping\Driver\PHPDriver`.
const PHP_DRIVER: &str = "Doctrine\\Persistence\\Mapping\\Driver\\PHPDriver";
/// `Doctrine\Persistence\Mapping\Driver\StaticPHPDriver`.
const STATIC_PHP_DRIVER: &str = "Doctrine\\Persistence\\Mapping\\Driver\\StaticPHPDriver";
/// `Doctrine\Persistence\Mapping\Driver\SymfonyFileLocator`.
const SYMFONY_FILE_LOCATOR: &str = "Doctrine\\Persistence\\Mapping\\Driver\\SymfonyFileLocator";

/// `final class DoctrineMongoDBMappingsPass extends RegisterMappingsPass`.
#[derive(Debug, Clone)]
pub struct DoctrineMongoDBMappingsPass(RegisterMappingsPass);

/// An entry of a factory's `$mappings`, `$directory => $namespace`.
///
/// Both are strings; the named fields keep them from being swapped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedNamespace {
    /// The directory of the mapping files.
    pub directory: String,
    /// The namespace of the classes they map.
    pub namespace: String,
}

/// `$mappings` (directory => namespace) as an array.
fn mapping_map(mappings: &[MappedNamespace]) -> PhpArray {
    mappings
        .iter()
        .map(|mapping| {
            (
                mapping.directory.as_str(),
                Value::from(mapping.namespace.as_str()),
            )
        })
        .collect()
}

/// A list of strings as an array.
fn list(values: &[String]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(v.as_str())))
}

impl DoctrineMongoDBMappingsPass {
    /// The class name.
    pub const CLASS: &'static str = "Doctrine\\Bundle\\MongoDBBundle\\DependencyInjection\\Compiler\\DoctrineMongoDBMappingsPass";

    /// `new DoctrineMongoDBMappingsPass($driver, $namespaces,
    /// $managerParameters, $enabledParameter)`: `driver` a `Definition`
    /// or `Reference` value, `enabled_parameter` `None` for `false`.
    pub fn new(
        driver: Value,
        namespaces: Vec<String>,
        manager_parameters: Vec<String>,
        enabled_parameter: Option<&str>,
    ) -> Self {
        let mut manager_parameters = manager_parameters;
        manager_parameters.push("doctrine_mongodb.odm.default_document_manager".to_owned());

        Self(RegisterMappingsPass::new(
            Self::CLASS,
            driver,
            namespaces,
            manager_parameters,
            "doctrine_mongodb.odm.%s_metadata_driver",
            enabled_parameter,
        ))
    }

    /// `createXmlMappingDriver($mappings, $managerParameters,
    /// $enabledParameter)`: `mappings` maps
    /// mapping directories to namespaces.
    pub fn create_xml_mapping_driver(
        mappings: &[MappedNamespace],
        manager_parameters: Vec<String>,
        enabled_parameter: Option<&str>,
    ) -> Self {
        let locator = Definition::new(
            Some(SYMFONY_FILE_LOCATOR),
            PhpArray::list([
                Value::from(mapping_map(mappings)),
                Value::from(".mongodb.xml"),
            ]),
        );
        let driver = Definition::new(Some(XML_DRIVER), PhpArray::list([Value::from(locator)]));

        Self::new(
            Value::from(driver),
            mappings
                .iter()
                .map(|mapping| mapping.namespace.clone())
                .collect(),
            manager_parameters,
            enabled_parameter,
        )
    }

    /// `createPhpMappingDriver($mappings, $managerParameters,
    /// $enabledParameter)`: `mappings` maps mapping directories to
    /// namespaces.
    pub fn create_php_mapping_driver(
        mappings: &[MappedNamespace],
        manager_parameters: Vec<String>,
        enabled_parameter: Option<&str>,
    ) -> Self {
        let locator = Definition::new(
            Some(SYMFONY_FILE_LOCATOR),
            PhpArray::list([Value::from(mapping_map(mappings)), Value::from(".php")]),
        );
        let driver = Definition::new(Some(PHP_DRIVER), PhpArray::list([Value::from(locator)]));

        Self::new(
            Value::from(driver),
            mappings
                .iter()
                .map(|mapping| mapping.namespace.clone())
                .collect(),
            manager_parameters,
            enabled_parameter,
        )
    }

    /// `createAttributeMappingDriver($namespaces, $directories,
    /// $managerParameters, $enabledParameter)`.
    pub fn create_attribute_mapping_driver(
        namespaces: Vec<String>,
        directories: &[String],
        manager_parameters: Vec<String>,
        enabled_parameter: Option<&str>,
    ) -> Self {
        let driver = Definition::new(
            Some(ATTRIBUTE_DRIVER),
            PhpArray::list([Value::from(list(directories))]),
        );

        Self::new(
            Value::from(driver),
            namespaces,
            manager_parameters,
            enabled_parameter,
        )
    }

    /// `createStaticPhpMappingDriver($namespaces, $directories,
    /// $managerParameters, $enabledParameter)`.
    pub fn create_static_php_mapping_driver(
        namespaces: Vec<String>,
        directories: &[String],
        manager_parameters: Vec<String>,
        enabled_parameter: Option<&str>,
    ) -> Self {
        let driver = Definition::new(
            Some(STATIC_PHP_DRIVER),
            PhpArray::list([Value::from(list(directories))]),
        );

        Self::new(
            Value::from(driver),
            namespaces,
            manager_parameters,
            enabled_parameter,
        )
    }
}

impl CompilerPassInterface for DoctrineMongoDBMappingsPass {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        self.0.process(container)
    }
}
