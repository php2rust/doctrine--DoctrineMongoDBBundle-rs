//! The profiler's panel, `Collector/mongodb.html.twig` (feature
//! `web-profiler`), with the compiled views of the web profiler port.
//! Upstream has no test for it.
//!
//! Upstream: none

#![expect(clippy::disallowed_types, reason = "Twig loaders are Rc")]

use std::rc::Rc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_doctrine_mongodb_odm::apm::CommandLogger;
use php2rs_doctrine_mongodb_odm_bundle::data_collector::CommandDataCollector;
use php2rs_doctrine_mongodb_odm_bundle::views;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::DataCollectorInterface as _;
use symfony_http_kernel::profiler::collector::{collector, collector_value};
use twig::{Environment, EnvironmentOptions};

use crate::test_case::{
    COLLECTED_CATEGORY, Collections, create_test_document_manager, declare_collected_category,
    has_server, new_object,
};

/// The blocks of the panel for the commands of `command_logger`.
fn render(command_logger: &CommandLogger, block: &[u8]) -> String {
    let mut data_collector = CommandDataCollector::new(command_logger.clone());
    data_collector.collect(&Request::default(), &Response::default(), None);

    let twig = Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    twig.set_loader(Rc::new(views::loader()));
    let output = twig
        .load(b"@DoctrineMongoDB/Collector/mongodb.html.twig")
        .unwrap()
        .render_block(
            &twig,
            block,
            php_array!["collector" => collector_value(collector(Box::new(data_collector)))],
        )
        .unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn panel_without_commands() {
    let command_logger = CommandLogger::new();

    assert_eq!("", render(&command_logger, b"toolbar").trim());
    let panel = render(&command_logger, b"panel");
    assert!(panel.contains("No commands were performed."), "{panel}");
}

#[test]
fn panel_with_a_command() {
    if !has_server() {
        return;
    }
    declare_collected_category();
    let dm = create_test_document_manager("bundle_profiler_panel", &[COLLECTED_CATEGORY]);
    let _collections = Collections::drop_at_end(&dm, &[COLLECTED_CATEGORY]);
    let command_logger = CommandLogger::new();
    command_logger.register();
    dm.persist(&new_object(
        COLLECTED_CATEGORY,
        vec![("name", "one".into())],
    ))
    .unwrap();
    dm.flush().unwrap();
    command_logger.unregister();

    let menu = render(&command_logger, b"menu");
    assert!(menu.contains("<strong>Doctrine MongoDB</strong>"), "{menu}");
    assert!(menu.contains("<svg"), "{menu}");
    assert!(menu.contains("<span>1</span>"), "{menu}");

    let panel = render(&command_logger, b"panel");
    assert!(panel.contains("bundle_profiler_panel"), "{panel}");
    assert!(
        panel.contains("{&quot;insert&quot;:&quot;Category&quot;,"),
        "{panel}"
    );
    // JSON_PRETTY_PRINT
    assert!(
        panel.contains("{\n    &quot;insert&quot;: &quot;Category&quot;,\n"),
        "{panel}"
    );
    assert!(!panel.contains("No commands were performed."), "{panel}");
}
