//! `ServiceRepositoryTest`. Not ported: `testRepositoryServiceWiring`, whose
//! `GridFS` repositories the ODM port has not.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/ServiceRepositoryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container's class registry is shared as an Arc"
)]

use std::sync::Arc;

use doctrine_mongodb_bundle::dependency_injection::DoctrineMongoDBExtension;
use doctrine_mongodb_bundle::dependency_injection::compiler::ServiceRepositoryCompilerPass;
use doctrine_mongodb_bundle::repository::ServiceDocumentRepository;
use php_value::php_array;
use php2rust_doctrine_persistence::php_reflection::{self, ClassInfo};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::{Alias, ContainerInterface as _, InvalidBehavior};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;

use crate::di_support::{FIXTURES, classes, container, dir, share};

/// `Fixtures\Bundles\RepositoryServiceBundle\$name`.
fn fixture(name: &str) -> String {
    format!("{FIXTURES}\\Bundles\\RepositoryServiceBundle\\{name}")
}

/// `setUp()`, on the test directory `dir`. The test does not get the two
/// repository services, so their classes have no Rust constructor.
fn set_up(dir: &str) -> SharedContainer {
    let repositories = [
        fixture("Repository\\TestCustomServiceRepoDocumentRepository"),
        fixture("Repository\\TestCustomServiceRepoGridFSRepository"),
    ];
    let mut registry = (*classes()).clone();
    for repository in &repositories {
        let manager_registry = ParameterMetadata::new(
            "registry",
            Some(doctrine_mongodb_bundle::ManagerRegistry::CLASS),
        );
        registry.add_class(
            ClassMetadata::class(repository)
                .with_parent(ServiceDocumentRepository::CLASS)
                .with_method(
                    MethodMetadata::public("__construct").with_parameters(vec![manager_registry]),
                ),
        );
    }

    let mut container = container(&php_array![
        "kernel.name" => "app",
        "kernel.debug" => false,
        "kernel.bundles" => php_array![
            "RepositoryServiceBundle" => fixture("RepositoryServiceBundle"),
        ],
        "kernel.cache_dir" => "/tmp",
        "kernel.environment" => "test",
        "kernel.root_dir" => "/tmp",
        "kernel.project_dir" => "/tmp",
        "kernel.container_class" => "Symfony\\Component\\DependencyInjection\\Container",
    ]);
    container.set_class_registry(Arc::new(registry));
    let mapping = php_array![
        "type" => "attribute",
        "dir" => format!("{dir}/Fixtures/Bundles/RepositoryServiceBundle/Document"),
        "prefix" => fixture("Document"),
    ];
    let config = php_array![
        "connections" => php_array!["default" => php_array![]],
        "document_managers" => php_array!["default" => php_array![
            "mappings" => php_array!["RepositoryServiceBundle" => mapping],
        ]],
    ];
    DoctrineMongoDBExtension::new()
        .load(&[config], &mut container)
        .unwrap();

    for repository in &repositories {
        container
            .register(repository, Some(repository))
            .unwrap()
            .set_public(false)
            .set_autowired(true)
            .set_autoconfigured(true);
        // create a public alias so we can use it below for testing
        container
            .set_alias(
                &format!("test_alias__{repository}"),
                Alias::new(repository.as_str(), true),
            )
            .unwrap();
    }

    container
        .add_compiler_pass(
            Pass::new(ServiceRepositoryCompilerPass),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();
    share(container)
}

#[test]
fn testInstantiatingServiceRepositoryForUnmappedClass() {
    let Some(dir) = dir() else {
        return;
    };
    let container = set_up(dir);
    let unmapped = fixture("Document\\TestUnmappedDocument");
    php_reflection::register_class(ClassInfo::class(&unmapped));

    let registry = container
        .get("doctrine_mongodb", InvalidBehavior::Exception)
        .unwrap()
        .as_ref()
        .and_then(ManagerRegistryObject::of)
        .expect("a ManagerRegistry");
    // new TestUnmappedDocumentRepository($registry)
    let Err(error) = ServiceDocumentRepository::with_class(
        &*registry,
        &unmapped,
        &fixture("Repository\\TestUnmappedDocumentRepository"),
    ) else {
        panic!("LogicException expected");
    };
    assert_eq!(error.class, "LogicException");
    assert_eq!(
        error.message.to_string_lossy(),
        format!(
            "Could not find the document manager for class \"{unmapped}\". Check your Doctrine configuration to make sure it is configured to load this document’s metadata."
        )
    );
}
