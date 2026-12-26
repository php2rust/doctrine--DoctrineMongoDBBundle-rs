//! `UniqueTest`, with its `UniqueDocumentDummyOne`,
//! `UniqueDocumentWithGroups` and `UniqueDocumentWithIdentifierFieldNames`
//! classes (declared in the class table, with their attributes).
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Validator/Constraints/UniqueTest.php

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_doctrine_mongodb_odm_bundle::validator::constraints::Unique;
use symfony_type_info::class_table::{self, ClassKind};
use symfony_validator::constraint::Constraint as _;
use symfony_validator::mapping::MetadataInterface as _;
use symfony_validator::mapping::class_metadata::ClassMetadata;
use symfony_validator::mapping::loader::{AttributeLoader, LoaderInterface as _};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

use crate::di_support::assert_same;

const NAMESPACE: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Validator\\Constraints\\";

/// `(name, value)` of an argument; `None` names a positional one.
type Arguments = Vec<(Option<&'static str>, Value)>;

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(
        values.iter().map(|value| Value::from(*value)),
    ))
}

/// `#[Unique(...$arguments)] class $short`, with public string properties.
fn declare(short: &str, properties: &[&str], arguments: Arguments) -> String {
    Unique::register();
    let class = format!("{NAMESPACE}{short}");
    let mut info = ClassInfo::new(&class);
    info.properties = properties
        .iter()
        .map(|name| PropertyInfo {
            name: (*name).to_owned(),
            class: class.clone(),
            visibility: Visibility::Public,
            set_visibility: None,
            kind: PropertyKind::Instance,
            hooks: Hooks::None,
            ty: None,
            default: None,
        })
        .collect();
    class_table::declare(info, ClassKind::Class);
    attribute::declare(
        &class,
        ClassAttributes {
            class: vec![Attribute {
                name: Unique::CLASS.to_owned(),
                arguments: arguments
                    .into_iter()
                    .map(|(name, value)| (name.map(str::to_owned), Argument::Value(value)))
                    .collect(),
            }],
            properties: Vec::new(),
            methods: Vec::new(),
        },
    );
    class
}

/// `$loader->loadClassMetadata($metadata)` and `[$constraint] =
/// $metadata->getConstraints()`.
fn load(class: &str) -> Unique {
    let mut metadata = ClassMetadata::new(class);
    let loader = AttributeLoader::default();
    assert!(loader.load_class_metadata(&mut metadata).unwrap());
    metadata.get_constraints()[0]
        .downcast_ref::<Unique>()
        .expect("a Unique")
        .clone()
}

#[test]
fn testWithDefaultProperty() {
    // #[Unique(['email'])]
    let constraint = load(&declare(
        "UniqueDocumentDummyOne",
        &["email"],
        vec![(None, list(&["email"]))],
    ));
    assert_same(list(&["email"]), constraint.fields.clone(), "");
    assert_eq!("doctrine_odm.mongodb.unique", constraint.validated_by());
    assert_eq!(None, constraint.em);
}

#[test]
fn testWithGroups() {
    // #[Unique(fields: 'email', groups: ['group1'])]
    let constraint = load(&declare(
        "UniqueDocumentWithGroups",
        &["email"],
        vec![
            (Some("fields"), Value::from("email")),
            (Some("groups"), list(&["group1"])),
        ],
    ));
    // (array) $constraint->fields
    assert_same("email", constraint.fields.clone(), "");
    assert_eq!(["group1"], *constraint.base().groups());
    assert_eq!("doctrine_odm.mongodb.unique", constraint.validated_by());
    assert_eq!(None, constraint.em);
}

#[test]
fn testWithIdentifierFieldNames() {
    let constraint = load(&declare(
        "UniqueDocumentWithIdentifierFieldNames",
        &["name", "email"],
        vec![
            (None, list(&["email"])),
            (None, Value::from("Custom message")),
            (Some("em"), Value::from("custom_em")),
            (Some("ignoreNull"), Value::Bool(false)),
            (Some("identifierFieldNames"), list(&["id", "name"])),
            (Some("groups"), list(&["group1", "group2"])),
        ],
    ));
    assert_same(list(&["email"]), constraint.fields.clone(), "");
    assert_eq!("Custom message", constraint.message);
    assert_eq!(Some("custom_em"), constraint.em.as_deref());
    assert_same(false, constraint.ignore_null.clone(), "");
    assert_same(
        list(&["id", "name"]),
        Value::from(constraint.identifier_field_names.clone()),
        "",
    );
    assert_eq!(["group1", "group2"], *constraint.base().groups());
    assert_eq!("doctrine_odm.mongodb.unique", constraint.validated_by());
}
