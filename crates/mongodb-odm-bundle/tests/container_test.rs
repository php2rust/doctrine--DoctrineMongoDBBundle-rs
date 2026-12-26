//! `ContainerTest`: which command loggers the extension registers.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/ContainerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::DoctrineMongoDBExtension;
use rstest::rstest;
use symfony_dependency_injection::extension::ExtensionInterface as _;
use symfony_dependency_injection::{ContainerBuilder, ContainerInterface as _, InvalidBehavior};

use crate::di_support::{container, share};

/// `setUp()`, then `$this->extension->load([$config], $this->container)`
/// with the options of the default document manager.
fn load(document_manager: PhpArray, debug: bool) -> ContainerBuilder {
    let mut container = container(&php_array![
        "kernel.bundles" => php_array![],
        "kernel.cache_dir" => "/tmp",
        "kernel.root_dir" => "/tmp",
        "kernel.project_dir" => "/tmp",
        "kernel.environment" => "test",
        "kernel.name" => "kernel",
        "kernel.debug" => debug,
        "kernel.container_class" => "Symfony\\Component\\DependencyInjection\\Container",
    ]);
    let config = php_array![
        "document_managers" => php_array!["default" => document_manager],
        "connections" => php_array!["default" => php_array![]],
    ];
    DoctrineMongoDBExtension::new()
        .load(&[config], &mut container)
        .unwrap();
    container
}

/// `$this->container->getDefinition($id)->hasTag($tag)`.
fn has_tag(container: &ContainerBuilder, id: &str, tag: &str) -> bool {
    container.get_definition(id).unwrap().has_tag(tag)
}

/// Compiles the container and gets the command logger registry, to make
/// sure the appropriate number of services has been registered.
fn fetch_command_logger_registry(mut container: ContainerBuilder) {
    container.compile(false).unwrap();
    let container = share(container);
    let registry = container
        .get(
            "doctrine_mongodb.odm.command_logger_registry",
            InvalidBehavior::Exception,
        )
        .unwrap();
    assert!(registry.as_ref().and_then(Value::as_object).is_some());
}

#[rstest]
// Logging is always enabled in debug mode
#[case::debug_mode_enabled(true, php_array![], true)]
// Logging is disabled by default when not in debug mode
#[case::debug_mode_disabled(false, php_array![], false)]
// Logging can be enabled by config
#[case::logging_enabled_by_config(true, php_array!["logging" => true], false)]
fn testLoggerConfig(#[case] expected: bool, #[case] config: PhpArray, #[case] debug: bool) {
    let container = load(config, debug);

    assert_eq!(
        expected,
        has_tag(
            &container,
            "doctrine_mongodb.odm.psr_command_logger",
            "doctrine_mongodb.odm.command_logger"
        )
    );

    fetch_command_logger_registry(container);
}

#[rstest]
// Profiling is always enabled in debug mode
#[case::debug_mode_enabled(true, php_array![], true)]
// Profiling is disabled by default when not in debug mode
#[case::debug_mode_disabled(false, php_array![], false)]
// Profiling can be enabled by config
#[case::profiling_enabled_by_config(true, php_array!["profiler" => true], false)]
fn testDataCollectorConfig(#[case] expected: bool, #[case] config: PhpArray, #[case] debug: bool) {
    let container = load(config, debug);

    for (id, tag) in [
        (
            "doctrine_mongodb.odm.data_collector.command_logger",
            "doctrine_mongodb.odm.command_logger",
        ),
        (
            "doctrine_mongodb.odm.stopwatch_command_logger",
            "doctrine_mongodb.odm.command_logger",
        ),
        ("doctrine_mongodb.odm.data_collector", "data_collector"),
    ] {
        assert_eq!(expected, has_tag(&container, id, tag), "{id}");
    }

    fetch_command_logger_registry(container);
}
