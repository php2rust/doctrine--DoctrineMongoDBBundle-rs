//! `DocumentValueResolverFunctionalTest`, with its `FooTestKernel`,
//! `FooBundle`'s `DocumentValueResolverController` and its `services.php`.
//!
//! The requests go to the kernel, without the test client.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DocumentValueResolverFunctionalTest.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/FooBundle/Controller/DocumentValueResolverController.php
//! Upstream: doctrine/mongodb-odm-bundle tests/Fixtures/FooBundle/config/services.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares the container (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, Value, php_array};
use php2rs_doctrine_mongodb_odm_bundle::argument_resolver::map_document;
use php2rs_doctrine_mongodb_odm_bundle::services::DocumentManagerObject;
use symfony_config::Error as ConfigError;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile, PhpFileLoader};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as HttpClasses, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::program::{self, Program};
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};

use crate::fixtures::FOO_BUNDLE;
use crate::kernel_test::get;
use crate::kernels::{TestKernel, framework};
use crate::test_case::{has_server, new_object};
use crate::test_kernel::{USER, declare_documents, upstream};

const CONTROLLER: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\Controller\\DocumentValueResolverController";
const NAMESPACE: &str = "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\";
/// The file of [`services`], in the package's directory.
const SERVICES: &str = "tests/Fixtures/FooBundle/config/services.php";
const RESPONSE: &str = "Symfony\\Component\\HttpFoundation\\Response";

/// `new Response($user->getId())`.
fn response(arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let id = arguments[0]
        .as_object()
        .expect("a User")
        .call_method("getId", &[])
        .expect("getId()")
        .expect("an identifier");
    let response = Response::new(id.to_php_string(), 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `public function $method(User $user): Response`.
fn action(method: &str, user: Parameter) -> Method {
    let name = format!("{CONTROLLER}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters([user]);
    Method::new(method, unbound).with_this(|_, arguments| response(arguments))
}

/// `#[MapDocument(mapping: ['identifier' => 'id'])]`.
fn mapping() -> Value {
    map_document(&php_array!["mapping" => php_array!["identifier" => "id"]])
        .unwrap()
        .object()
}

/// `#[MapDocument(expr: 'repository.find(identifier)')]`, which upstream's
/// controller has not.
fn expression() -> Value {
    map_document(&php_array!["expr" => "repository.find(identifier)"])
        .unwrap()
        .object()
}

/// `DocumentValueResolverController`, for the controller resolver.
fn declare_controller() {
    let mut classes = HttpClasses::new();
    let user = || Parameter::new("user").typed(USER);
    classes
        .declare_class(
            Class::new(CONTROLLER)
                .with_method(action("showUserByDefault", user()))
                .with_method(action(
                    "showUserWithMapping",
                    user().with_attributes([mapping()]),
                ))
                .with_method(action(
                    "showUserWithExpression",
                    user().with_attributes([expression()]),
                )),
        )
        .unwrap();
    program::declare(Program::new(classes, Registry::default()));
}

/// `DocumentValueResolverController`, for the container.
fn add_classes(registry: &mut ClassRegistry, upstream: &str) {
    let method = |name: &str| {
        MethodMetadata::public(name)
            .with_return_type(RESPONSE)
            .with_parameters(vec![ParameterMetadata::new("user", Some(USER))])
    };
    let mut class = ClassMetadata::class(CONTROLLER)
        .with_file(&format!(
            "{upstream}/tests/Fixtures/FooBundle/Controller/DocumentValueResolverController.php"
        ))
        .with_method(method("showUserByDefault"))
        .with_method(method("showUserWithMapping"))
        .with_method(method("showUserWithExpression"))
        .with_constructor(|_| {
            Ok(program::current()
                .classes
                .new_instance(CONTROLLER.as_bytes())
                .expect("the controller"))
        });
    class.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\HttpKernel\\Attribute\\AsController".to_owned(),
        arguments: php_array![],
    });
    registry.add_class(class);
    // symfony/expression-language is installed.
    for class in [
        "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage",
        "Symfony\\Component\\Routing\\Matcher\\ExpressionLanguageProvider",
    ] {
        registry.add_class(ClassMetadata::class(class));
    }
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
}

/// `tests/Fixtures/FooBundle/config/services.php`.
fn services(container_configurator: &ContainerConfigurator) -> DiResult<()> {
    let services = container_configurator.services()?;
    services.defaults().autowire(true)?.autoconfigure(true)?;

    services
        .load(NAMESPACE, "..")
        .exclude(["../{config,DataFixtures,Document}"]);
    Ok(())
}

fn register_php_files(loader: &PhpFileLoader) {
    if let Some(upstream) = upstream() {
        loader.register(
            &format!("{upstream}/{SERVICES}"),
            PhpFile::callable(ConfigCallable::new(|arguments| {
                services(&arguments.configurator)
            })),
        );
    }
}

fn configure_routes(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    routes
        .add("tv_user_show", "/user/{id}")?
        .controller(php_array![CONTROLLER, "showUserByDefault"])?;

    routes
        .add("user_with_mapping", "/user_with_mapping/{identifier}")?
        .controller(php_array![CONTROLLER, "showUserWithMapping"])?;

    routes
        .add("user_with_expression", "/user_with_expression/{identifier}")?
        .controller(php_array![CONTROLLER, "showUserWithExpression"])?;
    Ok(())
}

/// Saves `new User('user-identifier')`, and the response to `GET $path`.
fn request(database: &'static str, path: &str) {
    if !has_server() {
        return;
    }
    let Some(upstream) = upstream() else { return };
    declare_documents(&upstream);
    declare_controller();
    let kernel = TestKernel::new(
        "Doctrine\\Bundle\\MongoDBBundle\\Tests\\FooTestKernel",
        FOO_BUNDLE,
        move |c| {
            let mut options = framework();
            options.insert("test", Value::Bool(true));
            c.load_from_extension("framework", Some(options))?;

            c.load_from_extension(
                "doctrine_mongodb",
                Some(php_array![
                    "connections" => php_array![
                        "default" => php_array!["server" => "%env(MONGODB_URI)%"],
                    ],
                    "default_database" => database,
                    "document_managers" => php_array![
                        "default" => php_array![
                            "mappings" => php_array![
                                "App" => php_array![
                                    "is_bundle" => false,
                                    "type" => "attribute",
                                    "dir" => "%kernel.project_dir%/Document",
                                    "prefix" => "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle",
                                    "alias" => "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle",
                                ],
                            ],
                        ],
                    ],
                ]),
            )?;
            Ok(())
        },
    )
    .unwrap()
    .with_application(
        configure_routes,
        "/tests/Fixtures/FooBundle/",
        (SERVICES, register_php_files),
        add_classes,
    )
    .create("test");
    kernel.boot().unwrap();
    let container = kernel.get_container().unwrap();

    let dm = get(&container, "Doctrine\\ODM\\MongoDB\\DocumentManager");
    let dm = DocumentManagerObject::of(&dm).unwrap();
    let user = new_object(USER, vec![("id", Value::from("user-identifier"))]);

    dm.persist(&user).unwrap();
    dm.flush().unwrap();

    let request = Handle::new(Request::create(path).unwrap());
    let response = kernel
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, false)
        .unwrap();

    response.with(|response| {
        assert_eq!(200, response.get_status_code());
        assert_eq!(
            "user-identifier",
            response.get_content().unwrap().to_string_lossy()
        );
    });
    dm.remove(&user).unwrap();
    kernel.shutdown().unwrap();
}

#[test]
fn testWithoutConfiguration() {
    request("bundle_resolver", "/user/user-identifier");
}

#[test]
fn testWithConfiguration() {
    request(
        "bundle_resolver_mapping",
        "/user_with_mapping/user-identifier",
    );
}

#[test]
fn an_expression_finds_the_document() {
    request(
        "bundle_resolver_expression",
        "/user_with_expression/user-identifier",
    );
}
