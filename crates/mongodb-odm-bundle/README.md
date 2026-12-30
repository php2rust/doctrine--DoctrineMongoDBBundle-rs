<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-doctrine-mongodb-odm-bundle

A port of [doctrine/mongodb-odm-bundle](https://github.com/doctrine/DoctrineMongoDBBundle)
5.6.3 to Rust: the Symfony bundle of the Doctrine MongoDB ODM, with the behaviour of the PHP
package. It has the `doctrine_mongodb` configuration and its services, repositories as
services, the console commands, the fixtures, the form type, the `Unique` constraint, the
`#[MapDocument]` value resolver, the command loggers and the profiler's data collector. It is
a component to migrate PHP applications to Rust.

## Use

Return `DoctrineMongoDBBundle::new()` from `registerBundles()` of the kernel, and load the
`doctrine_mongodb` configuration:

```rust
container.load_from_extension(
    "doctrine_mongodb",
    Some(php_array![
        "connections" => php_array!["default" => php_array!["server" => "%env(MONGODB_URI)%"]],
        "default_database" => "app",
        "document_managers" => php_array!["default" => php_array!["auto_mapping" => true]],
    ]),
)?;
```

The application gives the Rust code of its own classes, for example with
`services::fixtures::register_fixture()`.

## Features

- `messenger`: the subscriber that clears the document managers after each message.
- `security-bundle`: the `mongodb` user provider of the security configuration.
- `web-profiler`: the panel of the profiler.

[The differences from PHP](https://github.com/php2rust/doctrine--DoctrineMongoDBBundle-rs/blob/main/docs/differences.md) are in the repository.

Unofficial; not affiliated with or endorsed by the Doctrine Project. MIT License, as
upstream: see [LICENSE](LICENSE) and [LICENSE-UPSTREAM](LICENSE-UPSTREAM).
