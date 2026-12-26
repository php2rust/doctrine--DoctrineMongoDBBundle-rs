//! `ServiceRepositoryTest`, with the documents and the repositories of
//! `RepositoryServiceBundle`.
//!
//! The repository classes are declared with their Rust constructors, as PHP
//! autoloads them. The repositories are compared by the ODM repository they
//! are.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/ServiceRepositoryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the class registry of the container is shared (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_doctrine_mongodb_odm::DocumentRepository;
use php2rs_doctrine_mongodb_odm::mapping::attributes::{
    ClassAttributes, Document, File, Id, MappingAttribute, register_attributes,
};
use php2rs_doctrine_mongodb_odm::object::declare_class;
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::DoctrineMongoDBExtension;
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::compiler::ServiceRepositoryCompilerPass;
use php2rs_doctrine_mongodb_odm_bundle::repository::{
    RepositoryObject, SERVICE_DOCUMENT_REPOSITORY_INTERFACE, ServiceDocumentRepository,
    repository_of,
};
use php2rs_doctrine_mongodb_odm_bundle::services::DocumentManagerObject;
use php2rs_doctrine_persistence::php_reflection::{ClassInfo, PropertyInfo, is_a, register_class};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_dependency_injection::{Alias, ContainerInterface, InvalidBehavior};
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;

use crate::di_support::{FIXTURES, classes, container, dir, share};

const DEFAULT_GRID_FS_REPOSITORY: &str =
    "Doctrine\\ODM\\MongoDB\\Repository\\DefaultGridFSRepository";
const MANAGER_REGISTRY: &str = "Doctrine\\Bundle\\MongoDBBundle\\ManagerRegistry";

/// `RepositoryServiceBundle\Document\$short::class`.
fn document(short: &str) -> String {
    format!("{FIXTURES}\\Bundles\\RepositoryServiceBundle\\Document\\{short}")
}

/// `RepositoryServiceBundle\Repository\$short::class`.
fn repository(short: &str) -> String {
    format!("{FIXTURES}\\Bundles\\RepositoryServiceBundle\\Repository\\{short}")
}

/// Declares a document class with `#[ODM\Id] private string $id`.
fn declare_document(short: &str, attribute: MappingAttribute) {
    let class = document(short);
    let dir = dir().unwrap();
    declare_class(
        ClassInfo::class(class.as_str())
            .file(format!(
                "{dir}/Fixtures/Bundles/RepositoryServiceBundle/Document/{short}.php"
            ))
            .property(PropertyInfo::typed("id", "string", false).private()),
    );
    register_attributes(
        ClassAttributes::new(class)
            .class(attribute)
            .property("id", [Id::default().into()]),
    );
}

fn declare_documents() {
    let with_repository = |short: &str| Document {
        repository_class: Some(repository(short)),
        ..Document::default()
    };
    declare_document("TestDefaultRepoDocument", Document::default().into());
    declare_document(
        "TestCustomClassRepoDocument",
        with_repository("TestCustomClassRepoRepository").into(),
    );
    declare_document(
        "TestCustomServiceRepoDocument",
        with_repository("TestCustomServiceRepoDocumentRepository").into(),
    );
    declare_document("TestDefaultRepoFile", File::default().into());
    let file = File {
        repository_class: Some(repository("TestCustomServiceRepoGridFSRepository")),
        ..File::default()
    };
    declare_document("TestCustomServiceRepoFile", file.into());

    register_class(
        ClassInfo::class(repository("TestCustomClassRepoRepository"))
            .extends(DocumentRepository::CLASS),
    );
    for short in [
        "TestCustomServiceRepoDocumentRepository",
        "TestCustomServiceRepoGridFSRepository",
    ] {
        register_class(
            ClassInfo::class(repository(short)).extends(ServiceDocumentRepository::CLASS),
        );
    }
    declare_class(ClassInfo::class(document("TestUnmappedDocument")));
}

/// A repository class whose constructor is `parent::__construct($registry,
/// $document::class)`.
fn service_repository(short: &str, document_class: String) -> ClassMetadata {
    let class = repository(short);
    ClassMetadata::class(&class)
        .with_interfaces(&[SERVICE_DOCUMENT_REPOSITORY_INTERFACE])
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![
            ParameterMetadata::new("registry", Some(MANAGER_REGISTRY)),
        ]))
        .with_constructor(move |arguments| {
            let registry = arguments
                .values()
                .next()
                .and_then(ManagerRegistryObject::of)
                .expect("a ManagerRegistry");
            ServiceDocumentRepository::with_class(&*registry, &document_class, &class)
                .map(|repository| RepositoryObject::value(Arc::new(repository)))
                .map_err(|e| {
                    Error::new(
                        ErrorKind::Other(e.class),
                        e.message.to_string_lossy().into_owned(),
                    )
                })
        })
}

/// `setUp()`: the compiled container; `None` when `upstream/` is not
/// fetched.
fn set_up() -> Option<Arc<dyn ContainerInterface>> {
    let dir = dir()?;
    declare_documents();
    let mut container = container(&php_array![
        "kernel.name" => "app",
        "kernel.debug" => false,
        "kernel.bundles" => php_array![
            "RepositoryServiceBundle" => format!("{FIXTURES}\\Bundles\\RepositoryServiceBundle\\RepositoryServiceBundle"),
        ],
        "kernel.cache_dir" => "/tmp",
        "kernel.environment" => "test",
        "kernel.root_dir" => dir,
        "kernel.project_dir" => dir,
        "kernel.container_class" => "Symfony\\Component\\DependencyInjection\\Container",
    ]);
    let services = [
        (
            "TestCustomServiceRepoDocumentRepository",
            "TestCustomServiceRepoDocument",
        ),
        (
            "TestCustomServiceRepoGridFSRepository",
            "TestCustomServiceRepoFile",
        ),
    ];
    let mut registry = (*classes()).clone();
    for (short, document_short) in services {
        registry.add_class(service_repository(short, document(document_short)));
    }
    container.set_class_registry(Arc::new(registry));
    let extension = DoctrineMongoDBExtension::new();
    container.register_extension(Arc::new(DoctrineMongoDBExtension::new()));

    extension
        .load(
            &[php_array![
                "connections" => php_array!["default" => php_array![]],
                "document_managers" => php_array![
                    "default" => php_array![
                        "mappings" => php_array![
                            "RepositoryServiceBundle" => php_array![
                                "type" => "attribute",
                                "dir" => format!("{dir}/Fixtures/Bundles/RepositoryServiceBundle/Document"),
                                "prefix" => format!("{FIXTURES}\\Bundles\\RepositoryServiceBundle\\Document"),
                            ],
                        ],
                    ],
                ],
            ]],
            &mut container,
        )
        .unwrap();

    for (short, _) in services {
        let class = repository(short);
        let def = container.register(&class, Some(&class)).unwrap();
        def.set_public(false);
        def.set_autowired(true);
        def.set_autoconfigured(true);
        // create a public alias so we can use it below for testing
        container
            .set_alias(&format!("test_alias__{class}"), Alias::new(&class, true))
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
    Some(share(container))
}

/// `$container->get($id)`.
fn get(container: &Arc<dyn ContainerInterface>, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `$repository instanceof $class`.
fn instance_of(repository: &DocumentRepository, class: &str) -> bool {
    is_a(repository.repository_class(), class)
}

#[test]
fn testRepositoryServiceWiring() {
    let Some(container) = set_up() else { return };
    let dm = DocumentManagerObject::of(&get(&container, "doctrine_mongodb.odm.document_manager"))
        .unwrap();
    let get_repository = |short: &str| dm.get_repository(&document(short)).unwrap();
    let get_service = |short: &str| {
        let service = get(&container, &format!("test_alias__{}", repository(short)));
        repository_of(&service).unwrap()
    };

    // traditional custom class repository
    let custom_class_repo = get_repository("TestCustomClassRepoDocument");
    assert!(instance_of(
        &custom_class_repo,
        &repository("TestCustomClassRepoRepository")
    ));
    // a smoke test, trying some methods
    assert_eq!(
        document("TestCustomClassRepoDocument"),
        custom_class_repo.get_class_name()
    );
    custom_class_repo.create_query_builder().unwrap();

    // generic DocumentRepository
    let generic_repository = get_repository("TestDefaultRepoDocument");
    assert!(instance_of(&generic_repository, DocumentRepository::CLASS));
    assert!(Arc::ptr_eq(
        &generic_repository,
        &get_repository("TestDefaultRepoDocument")
    ));
    // a smoke test, trying one of the methods
    assert_eq!(
        document("TestDefaultRepoDocument"),
        generic_repository.get_class_name()
    );

    // generic GridFSRepository
    let generic_grid_fs_repository = get_repository("TestDefaultRepoFile");
    assert!(instance_of(
        &generic_grid_fs_repository,
        DEFAULT_GRID_FS_REPOSITORY
    ));
    // a smoke test, trying one of the methods
    assert_eq!(
        document("TestDefaultRepoFile"),
        generic_grid_fs_repository.get_class_name()
    );

    // custom service repositories
    for (document_short, repository_short) in [
        (
            "TestCustomServiceRepoDocument",
            "TestCustomServiceRepoDocumentRepository",
        ),
        (
            "TestCustomServiceRepoFile",
            "TestCustomServiceRepoGridFSRepository",
        ),
    ] {
        let custom_service_repo = get_repository(document_short);
        assert!(Arc::ptr_eq(
            &custom_service_repo,
            &get_service(repository_short)
        ));
        // a smoke test, trying some methods
        assert_eq!(
            document(document_short),
            custom_service_repo.get_class_name()
        );
        custom_service_repo.create_query_builder().unwrap();
    }
}

#[test]
fn testInstantiatingServiceRepositoryForUnmappedClass() {
    let Some(container) = set_up() else { return };
    let registry = ManagerRegistryObject::of(&get(&container, "doctrine_mongodb")).unwrap();
    let error = ServiceDocumentRepository::with_class(
        &*registry,
        &document("TestUnmappedDocument"),
        &repository("TestUnmappedDocumentRepository"),
    )
    .err()
    .unwrap();
    assert_eq!("LogicException", error.class);
    assert_eq!(
        format!(
            "Could not find the document manager for class \"{}\". Check your Doctrine configuration to make sure it is configured to load this document’s metadata.",
            document("TestUnmappedDocument")
        ),
        error.message.to_string_lossy()
    );
}
