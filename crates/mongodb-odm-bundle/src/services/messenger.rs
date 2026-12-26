//! The constructor of `config/messenger.php`'s service (feature
//! `messenger`): the bridge's worker subscriber, which clears the document
//! managers after each message.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared by the container and the services that get them (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassRegistry, MethodMetadata};
use symfony_doctrine_bridge::messenger::DoctrineClearEntityManagerWorkerSubscriber;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_messenger::event::{WorkerMessageFailedEvent, WorkerMessageHandledEvent};

use super::bridge::manager_registry;
use super::{add, metadata};

/// Adds the constructor of the subscriber to `registry`, and its static
/// `getSubscribedEvents()`, which `RegisterListenersPass` calls while it
/// builds the container.
pub fn register_classes(registry: &mut ClassRegistry) {
    const CLASS: &str = DoctrineClearEntityManagerWorkerSubscriber::CLASS;
    let events = php_array![
        WorkerMessageHandledEvent::CLASS => "onWorkerMessageHandled",
        WorkerMessageFailedEvent::CLASS => "onWorkerMessageFailed",
    ];
    let subscriber = metadata(registry, CLASS).with_method(
        MethodMetadata::public("getSubscribedEvents")
            .with_static(true)
            .with_returns(Value::Array(events)),
    );
    registry.add_class(subscriber);
    add(registry, CLASS, |arguments| {
        let subscriber =
            DoctrineClearEntityManagerWorkerSubscriber::new(manager_registry(arguments, CLASS)?);
        Ok(CallableObject::subscriber(Arc::new(subscriber))
            .with_interfaces(&["Symfony\\Component\\EventDispatcher\\EventSubscriberInterface"])
            .into_value())
    });
}
