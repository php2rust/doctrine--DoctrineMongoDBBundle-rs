//! The recording of `oracle/recorders/both_bundles.php`, replayed: a
//! kernel with `DoctrineBundle` and `DoctrineMongoDBBundle`, in both
//! orders. Both bundles define services of the same classes
//! (`MappingDriverChain`, `ContainerAwareEventManager`, ...), which each
//! must get as its own. Both managers are created and their event
//! managers call the listeners; neither connects, so the tests need no
//! server.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles, containers and the class registry (Arc)"
)]

use std::result::Result as StdResult;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Once, PoisonError};
use std::{fs, ptr};

use doctrine_bundle::DoctrineBundle;
use doctrine_mongodb_bundle::DoctrineMongoDBBundle;
use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_event_manager::{
    EventArgs, EventListener, EventManagerInterface, ListenerError,
};
use php2rust_doctrine_mongodb_odm::document_manager::document_manager_of;
use rstest::rstest;
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_doctrine_bridge::manager_registry_object::ManagerRegistryObject;
use symfony_doctrine_bridge::services::{EventManagerObject, ListenerObject};
use symfony_framework_bundle::FrameworkBundle;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};

use crate::test_kernel::{
    DOCUMENT_NAMESPACE, ROOT, bundle_classes, classes, declare_documents, install, platform,
    upstream, validator_files,
};

/// `data/both_bundles.json`.
static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/both_bundles.json"
    ))
    .expect("tests/data/both_bundles.json");
    serde_json::from_str(&text).expect("JSON")
});

/// The recorder's `Listener` class.
const LISTENER: &str = "Listener";

/// `Listener::$calls`: the methods called.
type Calls = Arc<Mutex<Vec<String>>>;

/// `new Listener()`.
struct Listener(Calls);

impl EventListener for Listener {
    fn call(&self, event_name: &str, _: &dyn EventArgs) -> StdResult<(), ListenerError> {
        self.0.lock().unwrap().push(event_name.to_owned());
        Ok(())
    }

    fn class(&self) -> &str {
        LISTENER
    }
}

/// The recorder's `class TestKernel extends Kernel`.
struct BothBundlesKernel {
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    project_dir: String,
    upstream: String,
    /// `$doctrineBundles`: the bundles' short names, in order.
    doctrine_bundles: Vec<&'static str>,
}

impl BothBundlesKernel {
    /// The kernel, booted; `None` when `upstream/` is not fetched.
    fn boot(doctrine_bundles: Vec<&'static str>, calls: &Calls) -> Option<Arc<AppKernel<Self>>> {
        static KERNELS: AtomicUsize = AtomicUsize::new(0);
        static FILES: Once = Once::new();
        let upstream = upstream()?;
        install(&DATA);
        declare_documents(&upstream);
        FILES.call_once(|| validator_files(&DATA));
        let mut classes = classes(&DATA, &upstream);
        let calls = Arc::clone(calls);
        let listener = (*classes.class(LISTENER).expect("the recorded Listener"))
            .clone()
            .with_constructor(move |_| {
                let listener: Arc<dyn EventListener> = Arc::new(Listener(Arc::clone(&calls)));
                Ok(ListenerObject::value(LISTENER, &[], listener))
            });
        classes.add_class(listener);
        let subclass = Self {
            classes: Arc::new(classes),
            bundle_classes: bundle_classes(&DATA),
            project_dir: format!(
                "{}/sf_both_{}",
                *ROOT,
                KERNELS.fetch_add(1, Ordering::SeqCst)
            ),
            upstream,
            doctrine_bundles,
        };
        let kernel = Kernel::create("test", true, subclass).expect("new TestKernel()");
        kernel.boot().expect("boot()");
        Some(kernel)
    }

    /// The closure `registerContainerConfiguration()` loads.
    fn load(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_method_override" => false,
                "secret" => "S3CRET",
                "test" => true,
            ]),
        )?;
        container.load_from_extension(
            "doctrine",
            Some(php_array![
                "dbal" => php_array!["driver" => "pdo_sqlite", "memory" => true],
                "orm" => PhpArray::new(),
            ]),
        )?;
        container.load_from_extension(
            "doctrine_mongodb",
            Some(php_array![
                "connections" => php_array![
                    "default" => php_array!["server" => "mongodb://localhost:27017"],
                ],
                "default_database" => "mongo",
                "document_managers" => php_array![
                    "default" => php_array![
                        "auto_mapping" => true,
                        "mappings" => php_array![
                            "Document" => php_array![
                                "is_bundle" => false,
                                "type" => "attribute",
                                "dir" => format!("{}/tests/Fixtures/FooBundle/Document", self.upstream),
                                "prefix" => DOCUMENT_NAMESPACE,
                                "alias" => "Document",
                            ],
                        ],
                    ],
                ],
            ]),
        )?;
        container.register("logger", Some("Psr\\Log\\NullLogger"))?;
        container
            .register("orm_listener", Some(LISTENER))?
            .add_tag("doctrine.event_listener", php_array!["event" => "ormEvent"]);
        container.register("odm_listener", Some(LISTENER))?.add_tag(
            "doctrine_mongodb.odm.event_listener",
            php_array!["event" => "odmEvent"],
        );
        Ok(())
    }
}

impl KernelSubclass for BothBundlesKernel {
    fn class(&self) -> &'static str {
        "TestKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> =
            vec![Arc::new(FrameworkBundle::new(platform(&DATA)))];
        for bundle in &self.doctrine_bundles {
            bundles.push(match *bundle {
                "DoctrineBundle" => Arc::new(DoctrineBundle::new()),
                "DoctrineMongoDBBundle" => Arc::new(DoctrineMongoDBBundle::new()),
                other => panic!("{other}"),
            });
        }
        Ok(bundles)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "a failed test leaves nothing to undo"
    )]
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        self.load(&mut container.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.classes))
    }
}

/// `$kernel->getContainer()->get('test.service_container')->get($id)`.
fn get(container: &Arc<dyn ContainerInterface>, id: &str) -> Value {
    container
        .get("test.service_container", InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
        .as_object()
        .unwrap()
        .call_method("get", &[Value::from(id)])
        .expect("TestContainer::get()")
        .unwrap_or_else(|e| panic!("get({id}): {e:?}"))
}

/// `$manager->getEventManager() === $container->get($id)`.
fn is_service(manager: &Arc<dyn EventManagerInterface>, service: &Value) -> bool {
    let service = EventManagerObject::of(service).expect("a ContainerAwareEventManager");
    ptr::addr_eq(Arc::as_ptr(manager), Arc::as_ptr(&service))
}

#[rstest]
#[case::doctrine_bundle_first(0, vec!["DoctrineBundle", "DoctrineMongoDBBundle"])]
#[case::doctrine_mongodb_bundle_first(1, vec!["DoctrineMongoDBBundle", "DoctrineBundle"])]
fn a_kernel_with_both_bundles_creates_both_managers(
    #[case] order: usize,
    #[case] bundles: Vec<&'static str>,
) {
    let recorded = &DATA["orders"][order];
    assert_eq!(recorded[0], Json::from(bundles.clone()));
    let calls = Calls::default();
    let Some(kernel) = BothBundlesKernel::boot(bundles, &calls) else {
        return;
    };
    let container = kernel.get_container().unwrap();

    for service in recorded[1].as_array().unwrap() {
        let id = service[0].as_str().unwrap();
        let value = get(&container, id);
        let class = value.as_object().expect("an object").class().to_owned();
        assert_eq!(Some(&*class), service[1].as_str(), "{id}");
    }

    let manager = |id: &str| {
        ManagerRegistryObject::of(&get(&container, id))
            .expect("a manager registry")
            .get_manager(None)
            .unwrap()
    };
    let em =
        ObjectManagerObject::entity_manager_of(&ObjectManagerObject::value(&manager("doctrine")))
            .expect("an entity manager");
    let dm = document_manager_of(manager("doctrine_mongodb")).expect("a document manager");
    let event_managers = [em.get_event_manager(), dm.get_event_manager()];

    let shared = [
        is_service(
            &event_managers[0],
            &get(&container, "doctrine.dbal.default_connection.event_manager"),
        ),
        is_service(
            &event_managers[1],
            &get(
                &container,
                "doctrine_mongodb.odm.default_connection.event_manager",
            ),
        ),
    ];
    assert_eq!(Json::from(shared.to_vec()), recorded[2]);

    for (event_manager, expected) in event_managers.iter().zip(recorded[3].as_array().unwrap()) {
        calls.lock().unwrap().clear();
        event_manager.dispatch_event("ormEvent", None).unwrap();
        event_manager.dispatch_event("odmEvent", None).unwrap();
        assert_eq!(&Json::from(calls.lock().unwrap().clone()), expected);
    }

    kernel.shutdown().unwrap();
}
