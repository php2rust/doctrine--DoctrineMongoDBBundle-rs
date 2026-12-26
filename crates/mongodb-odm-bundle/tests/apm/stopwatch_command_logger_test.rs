//! `StopwatchCommandLoggerTest`.
//!
//! Upstream: doctrine/mongodb-odm-bundle tests/APM/StopwatchCommandLoggerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the logger and the test share the stopwatch (Arc)"
)]

use std::sync::Arc;

use php2rs_doctrine_mongodb_odm_bundle::apm::{
    CommandLoggerInterface as _, StopwatchCommandLogger,
};
use symfony_stopwatch::Stopwatch;

use crate::test_case::{
    COLLECTED_CATEGORY, Collections, create_test_document_manager, declare_collected_category,
    has_server, new_object,
};

#[test]
fn testItLogsStopwatchEvents() {
    if !has_server() {
        return;
    }
    declare_collected_category();
    let dm = create_test_document_manager("bundle_stopwatch", &[COLLECTED_CATEGORY]);
    let _collections = Collections::drop_at_end(&dm, &[COLLECTED_CATEGORY]);
    let stopwatch = Arc::new(Stopwatch::new(true));
    let command_logger = StopwatchCommandLogger::new(Some(Arc::clone(&stopwatch)));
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

    let events = stopwatch.get_section_events("__root__");

    assert_eq!(events.len(), 3);

    for (event_name, stopwatch_event) in events {
        let number = event_name.strip_prefix("mongodb_").unwrap();
        assert!(!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()));
        // The driver gives both events after the command ended: the period
        // can be zero (docs/differences.md).
        assert_eq!(1, stopwatch_event.get_periods().len());
        assert!(!stopwatch_event.is_started());
        assert_eq!(stopwatch_event.get_category(), "doctrine_mongodb");
    }

    command_logger.unregister();
}
