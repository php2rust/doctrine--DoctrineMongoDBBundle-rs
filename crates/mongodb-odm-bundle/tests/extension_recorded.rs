//! Replays `data/extension.json` (`oracle/recorders/extension.php`,
//! `scripts/record.sh extension`): `DoctrineMongoDBExtension` on each recorded
//! case, in the container `DoctrineMongoDBExtensionTest::getContainer()` builds
//! ("load": `load()` only; "compile": `DoctrineMongoDBBundle::build()`, `load()`
//! and `compile()` as `compileContainer()` does), and the definitions,
//! aliases and parameters it leaves, or the exception, compared with
//! PHP's.
//!
//! The class registry is the recorded one: what PHP's reflection says of
//! the classes the port names, on the oracle's install.
//! `kernel.project_dir` is `tests/data` (the recorder's
//! `/work/crates/mongodb-odm-bundle/tests/data`), so the mapping directories
//! exist in both.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the container's class registry is shared as an Arc"
)]

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::vectors::decode;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_doctrine_mongodb_odm_bundle::DoctrineMongoDBBundle;
use php2rs_doctrine_mongodb_odm_bundle::dependency_injection::DoctrineMongoDBExtension;
use serde_json::{Value as Json, json};
use symfony_config::composer::{set_installed_versions, set_pretty_versions};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::{Pass, ResolveChildDefinitionsPass};
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::recorded_classes::registry;
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::dump::{difference, dump_container};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/extension.json")).expect("extension.json")
});

/// The recorded classes.
static CLASSES: LazyLock<Arc<ClassRegistry>> =
    LazyLock::new(|| Arc::new(registry(&DATA["classes"], "vendor:/")));

/// The recorded classes (for the other extension tests).
pub fn classes() -> &'static Arc<ClassRegistry> {
    &CLASSES
}

/// The recorder's project directory.
const PHP_PROJECT_DIR: &str = "/work/crates/mongodb-odm-bundle/tests/data";

/// The project directory here.
const PROJECT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

/// The installed versions the tree asks Composer about.
pub fn installed() {
    let versions = DATA["versions"].as_object().expect("versions");
    for (package, version) in versions {
        set_installed_versions([(package.as_str(), version.as_str())]);
    }
    // The recording has the normalized versions; the extension gives the
    // MongoDB client the pretty one.
    set_pretty_versions([("doctrine/mongodb-odm", "2.17.5")]);
}

/// `DoctrineMongoDBExtensionTest::getContainer([])`, with `kernel.project_dir`.
fn container(debug: bool, classes: &Arc<ClassRegistry>) -> Result<ContainerBuilder> {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::clone(classes));
    for (name, value) in [
        ("kernel.debug", Value::from(debug)),
        ("kernel.bundles", Value::from(PhpArray::new())),
        ("kernel.bundles_metadata", Value::from(PhpArray::new())),
        ("kernel.cache_dir", Value::from("/tmp/cache")),
        ("kernel.build_dir", Value::from("/tmp/build")),
        ("kernel.environment", Value::from("test")),
        ("kernel.project_dir", Value::from(PROJECT_DIR)),
    ] {
        container.set_parameter(name, value)?;
    }
    for id in ["cache.system", "cache.app", "my_pool"] {
        container
            .register(id, Some("Symfony\\Component\\Cache\\Adapter\\ArrayAdapter"))?
            .set_public(true);
    }
    Ok(container)
}

fn build(
    mode: &str,
    debug: bool,
    configs: &[PhpArray],
    classes: &Arc<ClassRegistry>,
) -> Result<ContainerBuilder> {
    let mut container = container(debug, classes)?;
    if mode == "compile" {
        DoctrineMongoDBBundle::new().build(&mut container)?;
    }
    DoctrineMongoDBExtension::new().load(configs, &mut container)?;
    if mode == "compile" {
        let config = container.get_compiler_pass_config();
        config.set_optimization_passes(vec![Pass::new(ResolveChildDefinitionsPass::new())]);
        config.set_removing_passes(Vec::new());
        container.compile(false)?;
    }
    Ok(container)
}

/// The dump with this checkout's project directory written as the
/// recorder's.
fn outcome(result: Result<ContainerBuilder>) -> Json {
    let json = match result {
        Ok(container) => dump_container(&container),
        Err(e) => json!(["throws", e.class(), e.message()]),
    };
    let text = json.to_string().replace(PROJECT_DIR, PHP_PROJECT_DIR);
    serde_json::from_str(&text).expect("json")
}

/// Replays the cases of a recording on these classes.
fn replay(data: &Json, classes: &Arc<ClassRegistry>) {
    installed();
    let mut failures = Vec::new();
    let cases = data["cases"].as_array().expect("cases");
    for case in cases {
        let name = case[0].as_str().expect("name");
        let mode = case[1].as_str().expect("mode");
        let debug = case[2].as_bool().expect("debug");
        let Value::Array(configs) = decode(&case[3]).expect("configs") else {
            panic!("{name}: configs");
        };
        let configs: Vec<PhpArray> = configs
            .values()
            .map(|c| c.as_array().cloned().expect("a config array"))
            .collect();
        let actual = outcome(build(mode, debug, &configs, classes));
        if let Some(d) = difference(name, &case[4], &actual) {
            failures.push(d);
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

#[test]
fn extension_builds_containers_as_in_php() {
    replay(&DATA, &CLASSES);
}
