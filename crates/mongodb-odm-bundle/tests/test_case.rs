//! `TestCase::createTestDocumentManager()`, the documents of upstream's
//! `tests/Fixtures` and the helpers on their objects.
//!
//! Upstream's tests run one at a time on the server's default database;
//! here each has its own. A test that needs the server is skipped, with a
//! note on stderr, when `MONGODB_URI` is not set.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/TestCase.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/Cache/Collections.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/DataCollector/Category.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/Form/Category.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/Form/Document.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/Form/Guesser.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/Validator/Document.php

#![expect(
    clippy::disallowed_types,
    reason = "a document manager is shared (Arc), as PHP shares objects"
)]

use std::env;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value};
use php2rs_doctrine_collections::object::{ARRAY_COLLECTION, ArrayCollectionObject};
use php2rs_doctrine_mongodb_odm::configuration::AUTOGENERATE_FILE_NOT_EXISTS;
use php2rs_doctrine_mongodb_odm::mapping::attribute_driver::AttributeDriver;
use php2rs_doctrine_mongodb_odm::mapping::attributes::{
    ClassAttributes, Document, EmbedMany, EmbedOne, EmbeddedDocument, Field, Id, ReferenceMany,
    ReferenceOne, register_attributes,
};
use php2rs_doctrine_mongodb_odm::object::{declare_class, method, register_method};
use php2rs_doctrine_mongodb_odm::{Configuration, DocumentManager, types};
use php2rs_doctrine_persistence::mapping::driver::ClassNames;
use php2rs_doctrine_persistence::php_reflection::{
    self, ClassInfo, MethodInfo, PropertyInfo, ReflectionClass,
};
use php2rs_doctrine_persistence::{
    Connection, ConnectionRegistry, ManagerRegistry, ObjectManager, ObjectRepository,
};
use php2rs_mongodb_mongodb::Client;
use php2rs_mongodb_mongodb::php2rs_ext_mongodb::bson::ObjectId;
use symfony_form::php as forms;

/// `Fixtures\Cache\Collections::class`.
pub const COLLECTIONS: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Cache\\Collections";
const SOME_COLLECTION: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Cache\\SomeCollection";
const ANOTHER_COLLECTION: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Cache\\AnotherCollection";

/// `Fixtures\DataCollector\Category::class`.
pub const COLLECTED_CATEGORY: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\DataCollector\\Category";

/// `Fixtures\Form\Category::class`.
pub const FORM_CATEGORY: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Form\\Category";
/// `Fixtures\Form\Document::class`.
pub const FORM_DOCUMENT: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Form\\Document";
/// `Fixtures\Form\Guesser::class`.
pub const FORM_GUESSER: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Form\\Guesser";

/// `Fixtures\Validator\Document::class`.
pub const VALIDATOR_DOCUMENT: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Validator\\Document";
/// `Fixtures\Validator\EmbeddedDocument::class`.
pub const VALIDATOR_EMBEDDED_DOCUMENT: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\Validator\\EmbeddedDocument";

/// Whether `MONGODB_URI` names a server; a note on stderr without it.
pub fn has_server() -> bool {
    let has = env::var_os("MONGODB_URI").is_some_and(|uri| !uri.is_empty());
    if !has {
        eprintln!("skipped: MONGODB_URI is not set");
    }
    has
}

/// `createTestDocumentManager($paths)`: the manager of `documents` (the
/// classes in the paths) on `database`.
pub fn create_test_document_manager(database: &str, documents: &[&str]) -> Arc<DocumentManager> {
    let temp_dir = env::temp_dir().to_string_lossy().into_owned();
    let mut config = Configuration::new();
    config.set_auto_generate_proxy_classes(AUTOGENERATE_FILE_NOT_EXISTS);
    config.set_proxy_dir(&temp_dir);
    config.set_hydrator_dir(&temp_dir);
    config.set_proxy_namespace("SymfonyTests\\Doctrine");
    config.set_hydrator_namespace("SymfonyTests\\Doctrine");
    config.set_default_db(database);
    config.set_metadata_driver_impl(Arc::new(AttributeDriver::with_class_locator(Arc::new(
        ClassNames::new(documents.iter().copied()),
    ))));
    config.set_use_native_lazy_object(true);
    let uri = env::var("MONGODB_URI").unwrap_or_else(|_| "mongodb://127.0.0.1".to_owned());
    let client = Client::new(Some(&uri), &PhpArray::new(), &PhpArray::new()).unwrap();
    DocumentManager::create(Some(client), Some(config), None).unwrap()
}

/// `$dm->getDocumentCollection($class)->drop()` for each class
/// (`tearDown()`), when the test ends.
pub struct Collections {
    dm: Arc<DocumentManager>,
    classes: &'static [&'static str],
}

impl Collections {
    pub fn drop_at_end(dm: &Arc<DocumentManager>, classes: &'static [&'static str]) -> Self {
        Self {
            dm: Arc::clone(dm),
            classes,
        }
    }
}

impl Drop for Collections {
    fn drop(&mut self) {
        for class in self.classes {
            if let Ok(collection) = self.dm.get_document_collection(class) {
                let _ = collection.drop(&PhpArray::new());
            }
        }
    }
}

/// `new $class()`, with these properties set.
pub fn new_object(class: &str, properties: Vec<(&str, Value)>) -> Object {
    let object = ReflectionClass::new(class)
        .unwrap()
        .new_instance_without_constructor()
        .unwrap();
    for (name, value) in properties {
        php_reflection::write_property(&*object, name, Some(value)).unwrap();
    }
    object
}

/// `new ObjectId()`.
pub fn object_id() -> Value {
    Value::new_object(ObjectId::generate())
}

/// `new ArrayCollection($elements)`.
pub fn array_collection(elements: PhpArray) -> Value {
    Value::Object(ArrayCollectionObject::new(elements))
}

/// `__toString()` that returns `$this->name`.
fn to_string_is_name(class: &str) {
    register_method(
        class,
        "__toString",
        method(|this, _| php_reflection::read_property(&**this, "name").unwrap_or(Ok(Value::Null))),
    );
}

/// A reference to many documents, with `strategy: atomicSetArray`.
fn categories() -> ReferenceMany {
    let mut categories = ReferenceMany::target(FORM_CATEGORY);
    categories.reference.inversed_by = Some("documents".to_owned());
    categories.reference.field.strategy = Some("atomicSetArray".to_owned());
    categories
}

/// Declares `Fixtures\Cache\Collections` and its collection classes.
pub fn declare_cache() {
    for class in [SOME_COLLECTION, ANOTHER_COLLECTION] {
        declare_class(ClassInfo::class(class).extends(ARRAY_COLLECTION));
    }
    declare_class(
        ClassInfo::class(COLLECTIONS)
            .property(PropertyInfo::new("id"))
            .property(PropertyInfo::typed("coll", SOME_COLLECTION, false))
            .property(PropertyInfo::typed("refs", SOME_COLLECTION, false))
            .property(PropertyInfo::typed("another", ANOTHER_COLLECTION, false)),
    );
    let embed = |class: &str| EmbedMany {
        collection_class: Some(class.to_owned()),
        ..EmbedMany::default()
    };
    let refs = ReferenceMany {
        collection_class: Some(SOME_COLLECTION.to_owned()),
        ..ReferenceMany::default()
    };
    register_attributes(
        ClassAttributes::new(COLLECTIONS)
            .class(Document::default())
            .property("id", [Id::default().into()])
            .property("coll", [embed(SOME_COLLECTION).into()])
            .property("refs", [refs.into()])
            .property("another", [embed(ANOTHER_COLLECTION).into()]),
    );
}

/// Declares `Fixtures\DataCollector\Category`.
pub fn declare_collected_category() {
    declare_class(
        ClassInfo::class(COLLECTED_CATEGORY)
            .property(PropertyInfo::new("id").protected())
            .property(PropertyInfo::typed("name", "string", false)),
    );
    register_attributes(
        ClassAttributes::new(COLLECTED_CATEGORY)
            .class(Document::default())
            .property("id", [Id::default().into()])
            .property("name", [Field::typed(types::STRING).into()]),
    );
}

/// Declares the documents of `Fixtures\Form`.
pub fn declare_form() {
    for class in [FORM_CATEGORY, FORM_DOCUMENT, FORM_GUESSER] {
        forms::declare_class(class);
    }
    let to_string = || MethodInfo::new("__toString");
    declare_class(
        ClassInfo::class(FORM_CATEGORY)
            .property(PropertyInfo::new("id").protected())
            .property(PropertyInfo::typed("name", "string", false))
            .property(PropertyInfo::new("documents"))
            .method(to_string()),
    );
    to_string_is_name(FORM_CATEGORY);
    let mut documents = ReferenceMany::target(FORM_DOCUMENT);
    documents.reference.mapped_by = Some("categories".to_owned());
    register_attributes(
        ClassAttributes::new(FORM_CATEGORY)
            .class(Document::default())
            .property("id", [Id::default().into()])
            .property("name", [Field::typed(types::STRING).into()])
            .property("documents", [documents.into()]),
    );

    declare_class(
        ClassInfo::class(FORM_DOCUMENT)
            .property(PropertyInfo::new("id").protected())
            .property(PropertyInfo::typed("name", "string", false))
            .property(PropertyInfo::new("categories"))
            .method(to_string()),
    );
    to_string_is_name(FORM_DOCUMENT);
    register_attributes(
        ClassAttributes::new(FORM_DOCUMENT)
            .class(Document::default())
            .property("id", [Id::strategy("none").into()])
            .property("name", [Field::typed(types::STRING).into()])
            .property("categories", [categories().into()]),
    );

    let nullable =
        |name: &str, ty: &str| PropertyInfo::typed(name, ty, true).default_value(Value::Null);
    declare_class(
        ClassInfo::class(FORM_GUESSER)
            .property(PropertyInfo::new("id").protected())
            .property(nullable("name", "string"))
            .property(nullable("date", "DateTime"))
            .property(PropertyInfo::typed("ts", "DateTime", false))
            .property(PropertyInfo::new("categories"))
            .property(nullable("boolField", "bool"))
            .property(nullable("floatField", "float"))
            .property(nullable("intField", "int"))
            .property(PropertyInfo::typed("collectionField", "array", false))
            .property(PropertyInfo::typed("nonMappedField", "mixed", true)),
    );
    register_attributes(
        ClassAttributes::new(FORM_GUESSER)
            .class(Document::default())
            .property("id", [Id::strategy("none").into()])
            .property("name", [Field::default().into()])
            .property("date", [Field::typed(types::DATE).into()])
            .property("ts", [Field::typed(types::TIMESTAMP).into()])
            .property("categories", [categories().into()])
            .property("boolField", [Field::typed(types::BOOL).into()])
            .property("floatField", [Field::typed(types::FLOAT).into()])
            .property("intField", [Field::typed(types::INT).into()])
            .property("collectionField", [Field::typed(types::COLLECTION).into()]),
    );
}

/// Declares the documents of `Fixtures\Validator`.
pub fn declare_validator() {
    declare_class(
        ClassInfo::class(VALIDATOR_DOCUMENT)
            .property(PropertyInfo::new("id").protected())
            .property(PropertyInfo::typed("name", "string", false))
            .property(PropertyInfo::typed("hash", "array", false))
            .property(PropertyInfo::typed("collection", "array", false))
            .property(PropertyInfo::new("referenceOne"))
            .property(PropertyInfo::new("embedOne"))
            .property(
                PropertyInfo::typed("embedMany", "array", false)
                    .default_value(Value::Array(PhpArray::new())),
            ),
    );
    register_attributes(
        ClassAttributes::new(VALIDATOR_DOCUMENT)
            .class(Document::collection(
                "DoctrineMongoDBBundle_Tests_Validator_Document",
            ))
            .property("id", [Id::strategy("none").into()])
            .property("name", [Field::typed(types::STRING).into()])
            .property("hash", [Field::typed(types::HASH).into()])
            .property("collection", [Field::typed(types::COLLECTION).into()])
            .property(
                "referenceOne",
                [ReferenceOne::target(VALIDATOR_DOCUMENT).into()],
            )
            .property(
                "embedOne",
                [EmbedOne::target(VALIDATOR_EMBEDDED_DOCUMENT).into()],
            )
            .property(
                "embedMany",
                [EmbedMany::target(VALIDATOR_EMBEDDED_DOCUMENT).into()],
            ),
    );
    declare_class(
        ClassInfo::class(VALIDATOR_EMBEDDED_DOCUMENT)
            .property(PropertyInfo::typed("name", "string", false)),
    );
    register_attributes(
        ClassAttributes::new(VALIDATOR_EMBEDDED_DOCUMENT)
            .class(EmbeddedDocument)
            .property("name", [Field::typed(types::STRING).into()]),
    );
}

/// `createRegistryMock($name, $dm)`: a registry of one manager.
pub struct RegistryMock {
    pub name: &'static str,
    pub dm: Arc<DocumentManager>,
}

impl ConnectionRegistry for RegistryMock {
    fn get_default_connection_name(&self) -> String {
        panic!("getDefaultConnectionName() is not expected")
    }

    fn get_connection(&self, _: Option<&str>) -> Result<Connection, Thrown> {
        panic!("getConnection() is not expected")
    }

    fn get_connections(&self) -> Result<Vec<(String, Connection)>, Thrown> {
        panic!("getConnections() is not expected")
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        panic!("getConnectionNames() is not expected")
    }
}

impl ManagerRegistry for RegistryMock {
    fn get_default_manager_name(&self) -> String {
        self.name.to_owned()
    }

    fn get_manager(&self, name: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        assert_eq!(Some(self.name), name);
        Ok(self.dm.clone())
    }

    fn get_managers(&self) -> Result<Vec<(String, Arc<dyn ObjectManager>)>, Thrown> {
        Ok(vec![(self.name.to_owned(), self.dm.clone())])
    }

    fn reset_manager(&self, _: Option<&str>) -> Result<Arc<dyn ObjectManager>, Thrown> {
        panic!("resetManager() is not expected")
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        vec![(self.name.to_owned(), self.name.to_owned())]
    }

    fn get_repository(
        &self,
        _: &str,
        _: Option<&str>,
    ) -> Result<Arc<dyn ObjectRepository>, Thrown> {
        panic!("getRepository() is not expected")
    }

    fn get_manager_for_class(&self, _: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        Ok(None)
    }
}
