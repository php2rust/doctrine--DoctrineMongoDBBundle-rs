//! `TypeGuesserTest`, with its `GuesserTestType`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Form/Type/TypeGuesserTest.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Form/Type/GuesserTestType.php

#![expect(
    clippy::disallowed_types,
    reason = "the factory shares the form types (Arc)"
)]

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm_bundle::form::doctrine_mongodb_extension;
use php2rs_doctrine_mongodb_odm_bundle::services::document_manager_value;
use symfony_form::exception::Error;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_factory_interface::FormFactoryInterface as _;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_form::forms;
use symfony_options_resolver::OptionsResolver;

use crate::test_case::{
    FORM_CATEGORY, FORM_DOCUMENT, FORM_GUESSER, RegistryMock, create_test_document_manager,
    declare_form, has_server,
};

const GUESSER_TEST_TYPE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Form\\Type\\GuesserTestType";

/// `class GuesserTestType extends AbstractType`.
#[derive(Debug)]
struct GuesserTestType;

impl FormTypeInterface for GuesserTestType {
    fn class(&self) -> &'static str {
        GUESSER_TEST_TYPE
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let dm = options.get(&Key::from("dm")).cloned().unwrap_or_default();
        for (name, options) in [
            ("name", php_array![]),
            // Not setting "date_widget" is deprecated in Symfony 6.4
            ("date", php_array!["date_widget" => "single_text"]),
            ("ts", php_array!["date_widget" => "single_text"]),
            ("categories", php_array!["document_manager" => dm]),
            ("boolField", php_array![]),
            ("floatField", php_array![]),
            ("intField", php_array![]),
            ("collectionField", php_array![]),
            ("nonMappedField", php_array![]),
        ] {
            builder.add(name.into(), None, options)?;
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_default("data_class", FORM_GUESSER)
            .and_then(|resolver| resolver.set_required(["dm"]))
            .map(|_| ())
            .map_err(|e| panic!("{e}"))
    }

    fn get_block_prefix(&self) -> String {
        "guesser_test".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testTypesShouldBeGuessedCorrectly() {
    if !has_server() {
        return;
    }
    declare_form();
    let dm = create_test_document_manager(
        "bundle_form_guesser",
        &[FORM_DOCUMENT, FORM_CATEGORY, FORM_GUESSER],
    );
    let mut builder = forms::create_form_factory_builder();
    builder.add_extension(Arc::new(doctrine_mongodb_extension(Arc::new(
        RegistryMock {
            name: "default",
            dm: Arc::clone(&dm),
        },
    ))));
    builder.add_type(Arc::new(GuesserTestType));
    let form = builder
        .get_form_factory()
        .create(
            GUESSER_TEST_TYPE,
            Value::Null,
            php_array!["dm" => document_manager_value(dm)],
        )
        .unwrap();

    for (type_, name) in [
        ("text", "name"),
        ("document", "categories"),
        ("datetime", "date"),
        ("datetime", "ts"),
        ("checkbox", "boolField"),
        ("number", "floatField"),
        ("integer", "intField"),
        ("collection", "collectionField"),
        ("text", "nonMappedField"),
    ] {
        let config = form.get(name).unwrap().get_config();
        assert_eq!(
            type_,
            config.get_type().unwrap().get_block_prefix(),
            "{name}"
        );
    }
}
