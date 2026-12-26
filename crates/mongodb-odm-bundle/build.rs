//! Compiles the bundle's views (`resources/views`, as
//! `@DoctrineMongoDB/...`) into `views.rs`, with the feature
//! `web-profiler`.
//!
//! Upstream: none

#[cfg(feature = "web-profiler")]
use std::error::Error;

#[cfg(feature = "web-profiler")]
type AnyError = Box<dyn Error + Send + Sync>;

#[cfg(feature = "web-profiler")]
fn main() -> Result<(), AnyError> {
    use std::path::Path;
    use std::{env, fs, io};

    use twig::{Environment, compiler};

    const VIEWS: [&str; 2] = ["Collector/icon.svg", "Collector/mongodb.html.twig"];

    let dir = Path::new("resources/views");
    println!("cargo:rerun-if-changed={}", dir.display());
    let templates = VIEWS
        .iter()
        .map(|name| {
            Ok((
                format!("@DoctrineMongoDB/{name}").into_bytes(),
                fs::read(dir.join(name))?,
            ))
        })
        .collect::<Result<Vec<_>, io::Error>>()?;

    let environment = Environment::new(Vec::new()).map_err(|e| e.to_string())?;
    let module =
        compiler::compile_set(&environment, &templates).map_err(|e| format!("views: {e}"))?;
    fs::write(Path::new(&env::var("OUT_DIR")?).join("views.rs"), module)?;
    Ok(())
}

#[cfg(not(feature = "web-profiler"))]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}
