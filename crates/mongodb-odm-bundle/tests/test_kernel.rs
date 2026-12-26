//! The kernel of `oracle/recorders/kernel.php`.
//!
//! `FrameworkBundle` and `DoctrineMongoDBBundle`, configured as
//! zenstruck/foundry's `FoundryTestKernel` configures them, on the classes
//! PHP declared when `data/kernel.json` was recorded (`scripts/record.sh
//! kernel`), with the Rust constructors of the services the kernel's boot
//! creates. The mapped document is upstream's
//! `tests/Fixtures/FooBundle/Document/User.php`.
//!
//! The kernel builds its container at each boot (PHP dumps it under the
//! project directory).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles, containers and the class registry (Arc)"
)]

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Once, PoisonError};
use std::{env, fs, process};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_doctrine_mongodb_odm::mapping::attributes::{self, ClassAttributes};
use php2rs_doctrine_mongodb_odm::object::{declare_class, method, register_method};
use php2rs_doctrine_mongodb_odm_bundle::DoctrineMongoDBBundle;
use php2rs_doctrine_persistence::php_reflection::{
    ClassInfo, MethodInfo, PropertyInfo, read_property,
};
use serde_json::Value as Json;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, KernelInterface as _, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::{env_var_classes, recorded_classes, service_locator};
use symfony_finder::fs::realpath;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};

/// The namespace of the mapped documents.
const DOCUMENT_NAMESPACE: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\Document";
/// `User::class`.
pub const USER: &str =
    "Doctrine\\Bundle\\MongoDBBundle\\Tests\\Fixtures\\FooBundle\\Document\\User";

/// The upstream checkout; `None` when it is not fetched.
pub fn upstream() -> Option<String> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/doctrine/mongodb-odm-bundle"
    );
    if !Path::new(dir).is_dir() {
        eprintln!("skipped: {dir} is not fetched (run scripts/fetch-upstream.sh)");
        return None;
    }
    let real = realpath(dir.as_bytes()).expect("realpath");
    Some(String::from_utf8(real).expect("UTF-8 path"))
}

/// Declares `User`: `#[Document(collection: 'doctrine_mongodb_test_user')]`
/// with `#[Id(strategy: 'NONE')] $id`.
pub fn declare_documents(upstream: &str) {
    declare_class(
        ClassInfo::class(USER)
            .file(format!(
                "{upstream}/tests/Fixtures/FooBundle/Document/User.php"
            ))
            .property(PropertyInfo::new("id"))
            .method(MethodInfo::new("getId")),
    );
    register_method(
        USER,
        "getId",
        method(|this, _| read_property(&**this, "id").unwrap_or(Ok(Value::Null))),
    );
    attributes::register_attributes(
        ClassAttributes::new(USER)
            .class(attributes::Document::collection(
                "doctrine_mongodb_test_user",
            ))
            .property("id", [attributes::Id::strategy("NONE").into()]),
    );
}

/// `data/kernel.json`.
pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/kernel.json"
    ))
    .expect("tests/data/kernel.json");
    serde_json::from_str(&text).expect("JSON")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("mongodb-odm-bundle-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The classes PHP declared (upstream's files where they are here), with
/// the Rust constructors of the classes the kernel's boot creates.
pub fn classes(upstream: &str) -> ClassRegistry {
    let classes: Json = serde_json::from_str(
        &DATA["classes"]
            .to_string()
            .replace("ROOT/project", upstream),
    )
    .expect("classes");
    let mut registry = recorded_classes::registry(&classes, &ROOT);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry
}

/// `vendor/composer/installed.php` of the recorded install.
pub fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
}

/// The PHP extensions and `OPENSSL_CIPHER_*` constants of the recording.
pub fn platform() -> Platform {
    Platform {
        extensions: DATA["platform"]["extensions"]
            .as_array()
            .expect("extensions")
            .iter()
            .filter_map(|e| e.as_str().map(str::to_owned))
            .collect(),
        openssl_ciphers: DATA["platform"]["openssl_ciphers"]
            .as_object()
            .expect("openssl_ciphers")
            .iter()
            .map(|(name, value)| (name.clone(), value.as_i64().expect("cipher")))
            .collect(),
        ..Platform::default()
    }
}

/// The files of symfony/validator's constraint validators, empty:
/// `FrameworkBundle`'s `validator.php` loads `{validators_dir}/*Validator.php`
/// as services, which globs the directory.
pub fn validator_files() {
    static FILES: Once = Once::new();
    FILES.call_once(write_validator_files);
}

fn write_validator_files() {
    const DIR: &str = "ROOT/vendor/symfony/validator/Constraints/";
    fs::create_dir_all(DIR.replace("ROOT", &ROOT)).expect("validator dir");
    for file in DATA["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .filter_map(|class| class["file"].as_str())
    {
        if let Some(name) = file.strip_prefix(DIR)
            && !name.contains('/')
        {
            fs::write(file.replace("ROOT", &ROOT), b"").expect("validator file");
        }
    }
}

/// `class TestKernel extends Kernel`.
pub struct TestKernel {
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    project_dir: String,
    upstream: String,
    database: String,
}

impl TestKernel {
    /// `new TestKernel('test', true)` and `boot()`, with `database` as the
    /// default database; `None` when `upstream/` is not fetched.
    pub fn boot(database: &str) -> Option<Arc<AppKernel<Self>>> {
        static KERNELS: AtomicUsize = AtomicUsize::new(0);
        let upstream = upstream()?;
        install();
        declare_documents(&upstream);
        validator_files();
        let subclass = Self {
            classes: Arc::new(classes(&upstream)),
            // symfony/console is installed.
            bundle_classes: BundleClasses::new()
                .with(SERVICES_BUNDLE, Vec::new(), || {
                    Arc::new(ServicesBundle::bundle())
                })
                .with(
                    symfony_console_dependency_injection::CONSOLE_BUNDLE,
                    symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
                    || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
                )
                .with(
                    FrameworkBundle::CLASS,
                    FrameworkBundle::required_bundles(),
                    || Arc::new(FrameworkBundle::new(platform())),
                ),
            project_dir: format!(
                "{}/sf_kernel_{}",
                *ROOT,
                KERNELS.fetch_add(1, Ordering::SeqCst)
            ),
            upstream,
            database: database.to_owned(),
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
            "doctrine_mongodb",
            Some(php_array![
                "connections" => php_array![
                    "default" => php_array!["server" => "%env(resolve:MONGODB_URI)%"],
                ],
                "default_database" => self.database.as_str(),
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
        Ok(())
    }
}

impl KernelSubclass for TestKernel {
    fn class(&self) -> &'static str {
        "TestKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(platform())),
            Arc::new(DoctrineMongoDBBundle::new()),
        ])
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
