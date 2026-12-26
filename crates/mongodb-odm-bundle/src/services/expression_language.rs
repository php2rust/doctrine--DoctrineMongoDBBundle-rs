//! `ExpressionLanguage` as a service: the document value resolver's
//! (`doctrine_mongodb.odm.document_value_resolver.expression_language`),
//! which evaluates the `expr` of a `#[MapDocument]`.
//!
//! `DoctrineBundle` defines the class too. The first of the two bundles
//! gives it its constructor, so a service of either is called as a PHP
//! object here.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "a service is shared by the container and the services that get it (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_doctrine_bridge::argument_resolver::entity_value_resolver::ExpressionEvaluator;
use symfony_expression_language::expression_language::ExpressionLanguage;

use super::add;

/// `ExpressionLanguage::class`.
pub const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";

/// An `ExpressionLanguage` service.
struct ExpressionLanguageService(ExpressionLanguage);

impl fmt::Debug for ExpressionLanguageService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExpressionLanguageService")
            .finish_non_exhaustive()
    }
}

impl PhpObject for ExpressionLanguageService {
    fn class(&self) -> &str {
        EXPRESSION_LANGUAGE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["evaluate".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("evaluate").then(|| {
            let expression = arguments.first().and_then(Value::to_php_string);
            let values = arguments.get(1).and_then(Value::as_array).cloned();
            self.0
                .evaluate(
                    &*expression.unwrap_or_default().to_string_lossy(),
                    &values.unwrap_or_default(),
                )
                .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), 0))
        })
    }
}

/// The bridge's `ObjectRepositoryObject` with the list of its methods,
/// which an expression asks for before it calls one.
#[derive(Debug)]
struct Repository(Object);

impl PhpObject for Repository {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["find", "findAll", "findBy", "findOneBy", "getClassName"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }
}

/// `$values` with the repository that the bridge put there as a
/// [`Repository`].
fn with_repository(values: &PhpArray) -> PhpArray {
    let mut values = values.clone();
    if let Some(Value::Object(repository)) = values.get(&"repository".into()).cloned() {
        values.insert("repository", Value::new_object(Repository(repository)));
    }
    values
}

/// `$language->evaluate(...)`, for the value resolver.
pub(super) fn evaluator(language: Object) -> ExpressionEvaluator {
    Arc::new(move |expression, values| {
        language
            .call_method(
                "evaluate",
                &[
                    Value::from(expression),
                    Value::Array(with_repository(values)),
                ],
            )
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::evaluate()", language.class()),
                    0,
                ))
            })
    })
}

/// `new ExpressionLanguage()`.
pub(super) fn register(registry: &mut ClassRegistry) {
    add(registry, EXPRESSION_LANGUAGE, |_| {
        Ok(Value::new_object(ExpressionLanguageService(
            ExpressionLanguage::with_constants(None, Registry::with_core()),
        )))
    });
}
