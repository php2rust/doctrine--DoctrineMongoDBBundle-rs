//! The kernels of upstream's functional tests, which use
//! `MicroKernelTrait`: `CommandTestKernel`, `IntegrationTestKernel` and
//! `FooTestKernel`, one Rust type with what they differ in.
//!
//! The classes are those of `test_kernel` (`data/kernel.json`) and of
//! `fixtures`. Each kernel has its own directory and its own database:
//! the tests run in parallel. The kernels build their container at each
//! boot (PHP dumps it).
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/Command/CommandTestKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles, containers and the class registry (Arc)"
)]

use std::result::Result as StdResult;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm_bundle::DoctrineMongoDBBundle;
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::compiler::fixtures_compiler_pass::FIXTURE_TAG;
use symfony_config::Error as ConfigError;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::{Error, Result};
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFileLoader, SharedContainer};
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_http_kernel::kernel::{Kernel, KernelInterface};
use symfony_routing::loader::configurator::RoutingConfigurator;

use crate::fixtures::{
    COMMAND_BUNDLE, COMMAND_OTHER_FIXTURES, COMMAND_USER_FIXTURES, bundle, declare_command_user,
    register_classes,
};
use crate::test_kernel::{ROOT, classes, install, platform, upstream, validator_files};

type ConfigureContainer = dyn Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync;
type ConfigureRoutes = fn(&RoutingConfigurator) -> StdResult<(), ConfigError>;

/// A kernel of the functional tests.
pub struct TestKernel {
    class: &'static str,
    /// The bundle after `FrameworkBundle` and `DoctrineMongoDBBundle`.
    bundle: &'static str,
    configure_container: Box<ConfigureContainer>,
    configure_routes: ConfigureRoutes,
    register_php_files: fn(&PhpFileLoader),
    /// The file `configureContainer()` loads, under the package's directory.
    services: Option<&'static str>,
    /// `getProjectDir()`, under the package's directory.
    project_dir: &'static str,
    upstream: String,
    directory: String,
    classes: Arc<ClassRegistry>,
}

impl TestKernel {
    /// The kernel class `class`; `None` when `upstream/` is not fetched.
    pub fn new(
        class: &'static str,
        bundle: &'static str,
        configure_container: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
    ) -> Option<Self> {
        static KERNELS: AtomicUsize = AtomicUsize::new(0);
        let upstream = upstream()?;
        install();
        validator_files();
        let mut registry = classes(&upstream);
        register_classes(&mut registry, &upstream);
        registry.add_class(
            ClassMetadata::class(class).with_parent("Symfony\\Component\\HttpKernel\\Kernel"),
        );
        Some(Self {
            class,
            bundle,
            configure_container: Box::new(configure_container),
            configure_routes: |_| Ok(()),
            register_php_files: |_| {},
            services: None,
            project_dir: "",
            upstream,
            directory: format!(
                "{}/micro_kernel_{}",
                *ROOT,
                KERNELS.fetch_add(1, Ordering::SeqCst)
            ),
            classes: Arc::new(registry),
        })
    }

    /// `configureRoutes()`, `getProjectDir()` and the PHP files of a
    /// kernel with routes, and more classes.
    pub fn with_application(
        mut self,
        configure_routes: ConfigureRoutes,
        project_dir: &'static str,
        (services, register_php_files): (&'static str, fn(&PhpFileLoader)),
        add_classes: impl FnOnce(&mut ClassRegistry, &str),
    ) -> Self {
        self.configure_routes = configure_routes;
        self.project_dir = project_dir;
        self.services = Some(services);
        self.register_php_files = register_php_files;
        let mut classes = (*self.classes).clone();
        add_classes(&mut classes, &self.upstream);
        self.classes = Arc::new(classes);
        self
    }

    /// `new $class($environment, false)`.
    pub fn create(self, environment: &str) -> Arc<dyn KernelInterface> {
        Kernel::create(environment, false, MicroKernel::new(self)).expect("a kernel")
    }
}

impl MicroKernelSubclass for TestKernel {
    fn class(&self) -> &str {
        self.class
    }

    fn platform(&self) -> Platform {
        platform()
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(platform())),
            Arc::new(DoctrineMongoDBBundle::new()),
            bundle(&self.upstream, self.bundle),
        ])
    }

    /// `configureContainer(ContainerBuilder $c, LoaderInterface $loader)`.
    fn configure_container_type(&self) -> Option<&'static str> {
        Some("Symfony\\Component\\DependencyInjection\\ContainerBuilder")
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "a failed test leaves nothing to undo"
    )]
    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _container: &ContainerConfigurator,
        loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        (self.configure_container)(&mut builder.lock().unwrap_or_else(PoisonError::into_inner))?;
        if let Some(services) = self.services {
            // The loader locks the builder.
            loader
                .load(&Value::from(format!("{}/{services}", self.upstream)), None)
                .map_err(|e| Error::logic(e.to_string()))?;
        }
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> StdResult<(), ConfigError> {
        (self.configure_routes)(routes)
    }

    fn register_php_files(&self, loader: &PhpFileLoader) {
        (self.register_php_files)(loader);
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}{}", self.upstream, self.project_dir))
    }

    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.directory.clone())
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(ROOT.clone()))
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.classes))
    }
}

/// `['secret' => 'foo', 'router' => ['utf8' => false],
/// 'http_method_override' => false]`.
pub fn framework() -> PhpArray {
    php_array![
        "secret" => "foo",
        "router" => php_array!["utf8" => false],
        "http_method_override" => false,
    ]
}

/// `new CommandTestKernel('test', false)`, on `database`; `None` when
/// `upstream/` is not fetched.
pub fn command_test_kernel(database: &'static str) -> Option<Arc<dyn KernelInterface>> {
    let kernel = TestKernel::new(
        "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Command\\CommandTestKernel",
        COMMAND_BUNDLE,
        move |container| {
            container.load_from_extension("framework", Some(framework()))?;

            container.load_from_extension(
                "doctrine_mongodb",
                Some(php_array![
                    "connections" => php_array![
                        "default" => php_array!["server" => "%env(MONGODB_URI)%"],
                    ],
                    "default_database" => database,
                    "document_managers" => php_array![
                        "command_test" => php_array![
                            "connection" => "default",
                            "mappings" => php_array!["CommandBundle" => Value::Null],
                        ],
                        "command_test_without_documents" => php_array!["connection" => "default"],
                    ],
                ]),
            )?;

            container
                .autowire(COMMAND_USER_FIXTURES, Some(COMMAND_USER_FIXTURES))?
                .add_tag(FIXTURE_TAG, php_array!["group" => "test_group"]);

            container
                .autowire(COMMAND_OTHER_FIXTURES, Some(COMMAND_OTHER_FIXTURES))?
                .add_tag(FIXTURE_TAG, PhpArray::new());
            Ok(())
        },
    )?;
    declare_command_user(&kernel.upstream);
    Some(kernel.create("test"))
}
