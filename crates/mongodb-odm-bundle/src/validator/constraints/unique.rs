//! Port of `Doctrine\Bundle\MongoDBBundle\Validator\Constraints\Unique`:
//! the constraint for the unique document validator.
//!
//! PHP's class extends the bridge's `UniqueEntity`; here it holds one, and
//! [`UniqueValidator`] gives that one to the bridge's validator.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Validator/Constraints/Unique.php

#![expect(
    clippy::disallowed_types,
    reason = "the validator shares its constraints (Arc)"
)]

use std::ops::Deref;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_doctrine_bridge::validator::constraints::{UniqueEntity, UniqueEntityValidator};
use symfony_validator::constraint::{
    Constraint, ConstraintBase, ConstraintRef, Targets, is_constraint_class,
};
use symfony_validator::constraint_validator::ConstraintValidatorInterface;
use symfony_validator::constraints::ClassName;
use symfony_validator::constraints::arguments::{self, Bound, Signature};
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::exception::Error;

/// `#[Unique]`: a class attribute, repeatable (`class Unique extends
/// UniqueEntity`).
#[derive(Debug, Clone, PartialEq)]
pub struct Unique(UniqueEntity);

impl Unique {
    /// `Unique::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Validator\\Constraints\\Unique";

    /// The default `$service`.
    pub const SERVICE: &'static str = "doctrine_odm.mongodb.unique";

    /// The constructor's signature.
    pub const SIGNATURE: Signature = Signature {
        class: Self::CLASS,
        ..UniqueEntity::SIGNATURE
    };

    /// `new Unique($fields)`: the other options keep their defaults.
    #[must_use]
    pub fn new(fields: impl Into<Value>) -> Self {
        let mut parent = UniqueEntity::new(fields);
        Self::SERVICE.clone_into(&mut parent.service);
        Self(parent)
    }

    /// `new Unique(...)` with the options of `parent`, whose service is the
    /// constraint's.
    #[must_use]
    pub const fn with_options(parent: UniqueEntity) -> Self {
        Self(parent)
    }

    /// `new Unique(...)` from bound arguments.
    ///
    /// # Errors
    ///
    /// Upstream's errors for arguments of the wrong type.
    pub fn from_arguments(bound: &mut Bound) -> Result<ConstraintRef, Error> {
        let service = bound.string("service")?;
        let parent = UniqueEntity::from_arguments(bound)?;
        let mut parent = parent
            .downcast_ref::<UniqueEntity>()
            .cloned()
            .ok_or_else(|| Error::unexpected_constraint(parent.class(), UniqueEntity::CLASS))?;
        parent.service = service.unwrap_or_else(|| Self::SERVICE.to_owned());
        Ok(Arc::new(Self(parent)))
    }

    /// Lets the validator build the constraint from attributes and
    /// arguments, as PHP's autoloader finds the class.
    pub fn register() {
        arguments::register(Self::SIGNATURE, Self::from_arguments);
    }
}

impl Deref for Unique {
    type Target = UniqueEntity;

    fn deref(&self) -> &UniqueEntity {
        &self.0
    }
}

impl ClassName for Unique {
    const NAME: &'static str = Self::CLASS;
}

impl PhpObject for Unique {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.0.php_properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        is_constraint_class(class) || UniqueEntity::CLASS.eq_ignore_ascii_case(class)
    }
}

impl Constraint for Unique {
    fn base(&self) -> &ConstraintBase {
        self.0.base()
    }

    fn validated_by(&self) -> String {
        self.0.validated_by()
    }

    fn get_targets(&self) -> Targets {
        self.0.get_targets()
    }

    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        self.0.error_names()
    }

    fn constraint_eq(&self, other: &dyn Constraint) -> bool {
        other
            .downcast_ref::<Self>()
            .is_some_and(|other| self == other)
    }

    fn clone_constraint(&self) -> ConstraintRef {
        Arc::new(self.clone())
    }
}

/// The bridge's `UniqueEntityValidator`, which also accepts [`Unique`].
#[derive(Debug)]
pub struct UniqueValidator(pub UniqueEntityValidator);

impl ConstraintValidatorInterface for UniqueValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = constraint
            .downcast_ref::<Unique>()
            .map_or(constraint, |unique| &unique.0);
        self.0.validate(value, constraint, context)
    }
}
