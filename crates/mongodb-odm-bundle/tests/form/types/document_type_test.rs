//! `DocumentTypeTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Form/Type/DocumentTypeTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry and the test share the document manager (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm::DocumentManager;
use php2rs_doctrine_mongodb_odm::document_manager::document_manager_of;
use php2rs_doctrine_mongodb_odm_bundle::form::doctrine_mongodb_extension;
use php2rs_doctrine_mongodb_odm_bundle::form::types::DocumentType;
use php2rs_doctrine_mongodb_odm_bundle::services::document_manager_value;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_form::extension::core::types::form_type;
use symfony_form::form_factory::FormFactory;
use symfony_form::form_factory_interface::FormFactoryInterface as _;
use symfony_form::{FormRef, forms};

use crate::di_support::assert_same;
use crate::test_case::{
    Collections, FORM_CATEGORY, FORM_DOCUMENT, RegistryMock, array_collection,
    create_test_document_manager, declare_form, has_server, new_object, object_id,
};

/// `TypeTestCase::setUp()` with `getExtensions()`.
pub fn factory(dm: &Arc<DocumentManager>) -> Arc<FormFactory> {
    let mut builder = forms::create_form_factory_builder();
    builder.add_extension(Arc::new(doctrine_mongodb_extension(Arc::new(
        RegistryMock {
            name: "default",
            dm: Arc::clone(dm),
        },
    ))));
    builder.get_form_factory()
}

/// `setUp()`.
fn set_up(database: &str) -> (Arc<DocumentManager>, Arc<FormFactory>) {
    declare_form();
    let dm = create_test_document_manager(database, &[FORM_DOCUMENT, FORM_CATEGORY]);
    let factory = factory(&dm);
    (dm, factory)
}

/// `assertSame($this->dm, $field->getConfig()->getOption('em'))`.
fn assert_em(dm: &Arc<DocumentManager>, field: &FormRef) {
    let em = field.get_config().get_option("em", Value::Null);
    let em = document_manager_of(ObjectManagerObject::manager_of(&em).unwrap()).unwrap();
    assert!(Arc::ptr_eq(dm, &em));
}

#[test]
fn testDocumentManagerOptionSetsEmOption() {
    if !has_server() {
        return;
    }
    let (dm, factory) = set_up("bundle_form_em");
    let field = factory
        .create_named(
            "name",
            DocumentType::CLASS,
            Value::Null,
            php_array![
                "class" => FORM_DOCUMENT,
                "document_manager" => "default",
            ],
        )
        .unwrap();

    assert_em(&dm, &field);
}

#[test]
fn testDocumentManagerInstancePassedAsOption() {
    if !has_server() {
        return;
    }
    let (dm, factory) = set_up("bundle_form_dm");
    let field = factory
        .create_named(
            "name",
            DocumentType::CLASS,
            Value::Null,
            php_array![
                "class" => FORM_DOCUMENT,
                "document_manager" => document_manager_value(Arc::clone(&dm)),
            ],
        )
        .unwrap();

    assert_em(&dm, &field);
}

#[test]
fn testSettingDocumentManagerAndEmOptionShouldThrowException() {
    let (_, factory) = set_up("bundle_form_both");
    let error = factory
        .create_named(
            "name",
            DocumentType::CLASS,
            Value::Null,
            php_array![
                "document_manager" => "default",
                "em" => "default",
            ],
        )
        .err()
        .unwrap();

    // A subclass of `InvalidArgumentException`: "class" is missing.
    assert_eq!(
        "Symfony\\Component\\OptionsResolver\\Exception\\MissingOptionsException",
        error.class.name()
    );
    assert_eq!(
        "An error has occurred resolving the options of the form \"Doctrine\\Bundle\\MongoDBBundle\\Form\\Type\\DocumentType\": The required option \"class\" is missing.",
        error.message
    );
}

#[test]
fn testManyToManyReferences() {
    if !has_server() {
        return;
    }
    let (dm, factory) = set_up("bundle_form_many");
    let _collections = Collections::drop_at_end(&dm, &[FORM_DOCUMENT, FORM_CATEGORY]);
    let category = |name: &str| -> Object {
        let category = new_object(
            FORM_CATEGORY,
            vec![
                ("name", Value::from(name)),
                ("documents", array_collection(PhpArray::new())),
            ],
        );
        dm.persist(&category).unwrap();
        category
    };
    let category_one = category("one");
    category("two");

    let document = new_object(
        FORM_DOCUMENT,
        vec![
            ("id", object_id()),
            ("name", Value::from("document")),
            (
                "categories",
                array_collection(php_array![Value::Object(category_one)]),
            ),
        ],
    );
    dm.persist(&document).unwrap();

    dm.flush().unwrap();

    let form = factory
        .create(form_type::CLASS, Value::Object(document), PhpArray::new())
        .unwrap();
    form.add(
        "categories".into(),
        Some(DocumentType::CLASS),
        &php_array![
            "class" => FORM_CATEGORY,
            "multiple" => true,
            "expanded" => true,
            "document_manager" => "default",
        ],
    )
    .unwrap();

    let view = form.create_view(None).unwrap();
    let category_view = view.offset_get("categories").unwrap();

    assert_eq!(2, category_view.children().len());
    for (name, checked) in [("0", true), ("1", false)] {
        let choice = form.get("categories").unwrap().get(name).unwrap();
        assert_same(
            checked,
            choice.create_view(None).unwrap().var("checked"),
            name,
        );
    }
}
