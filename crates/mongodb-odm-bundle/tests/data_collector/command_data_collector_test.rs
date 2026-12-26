//! `CommandDataCollectorTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/DataCollector/CommandDataCollectorTest.php

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_doctrine_mongodb_odm::apm::CommandLogger;
use php2rs_doctrine_mongodb_odm_bundle::data_collector::CommandDataCollector;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::DataCollectorInterface as _;

use crate::di_support::assert_same;
use crate::test_case::{
    COLLECTED_CATEGORY, Collections, create_test_document_manager, declare_collected_category,
    has_server, new_object,
};

/// `$command[$name]`.
fn at(command: &Value, name: &str) -> Value {
    command
        .as_array()
        .and_then(|command| command.get(&Key::from(name)))
        .cloned()
        .unwrap()
}

#[test]
fn testCollector() {
    if !has_server() {
        return;
    }
    declare_collected_category();
    let dm = create_test_document_manager("bundle_data_collector", &[COLLECTED_CATEGORY]);
    let _collections = Collections::drop_at_end(&dm, &[COLLECTED_CATEGORY]);
    let command_logger = CommandLogger::new();
    command_logger.register();

    let category = new_object(COLLECTED_CATEGORY, vec![("name", "one".into())]);

    dm.persist(&category).unwrap();
    dm.flush().unwrap();

    dm.remove(&category).unwrap();
    dm.flush().unwrap();

    dm.get_repository(COLLECTED_CATEGORY)
        .unwrap()
        .find_all()
        .unwrap();

    let mut collector = CommandDataCollector::new(command_logger.clone());
    collector.collect(&Request::default(), &Response::default(), None);

    assert_eq!(collector.get_command_count(), 3);
    assert!(collector.get_time() > 0);

    let commands = collector.get_commands();
    for (command, name) in commands.values().zip(["insert", "delete", "find"]) {
        let sent = at(command, "command");
        let collection = sent.as_object().unwrap().properties();
        assert_same(
            "Category",
            collection.get(&Key::from(name)).cloned().unwrap(),
            name,
        );
        assert!(matches!(at(command, "durationMicros"), Value::Int(time) if time > 0));
    }

    command_logger.unregister();
}
