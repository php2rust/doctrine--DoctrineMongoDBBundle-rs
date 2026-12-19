# doctrine--DoctrineMongoDBBundle-rs

<a href="https://www.php2rust.io/"><img src="php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://www.php2rust.io/) · [All projects](https://github.com/php2rust)

## Purpose

The main purpose of php2rust is to support the migration of applications
built on PHP's Symfony framework to Rust. The long-term goal is to replace
all non-Rust code in those applications while preserving application behavior.

Dependencies are ported as separate projects to keep the code modular,
reduce complexity, and make each component easier to develop and maintain.

**These ports are migration components, not drop-in replacements for PHP
packages.** They provide building blocks for converting applications to Rust;
they are not intended to be installed in an existing PHP application as
package substitutes. Supported behavior is limited to each project's
documented scope.

An unofficial Rust port of [doctrine/mongodb-odm-bundle](https://github.com/doctrine/DoctrineMongoDBBundle) 5.6.3 (DoctrineMongoDBBundle), the Symfony bundle of the Doctrine MongoDB ODM: the `doctrine_mongodb` configuration, `DoctrineMongoDBExtension` and the services it defines, limited to the parts zenstruck/foundry's test kernel uses. It builds on php2rust/symfony--symfony-rs's DependencyInjection and on [php2rust/doctrine--mongodb-odm-rs](https://github.com/php2rust/doctrine--mongodb-odm-rs). The upstream revision is pinned in `parity/packages.tsv`; `parity/classes/` lists every upstream file and whether it is ported.

## Status

| Package | Tests | Ported | n/a | Pending |
|---|---:|---:|---:|---:|
| doctrine/mongodb-odm-bundle | 110 | 50 | 14 | 46 |
| **Total** | 110 | 50 | 14 | 46 |

## Differences from upstream

- `DoctrineMongoDBMappingsPass`'s XML and PHP factories take `MappedNamespace`
  values (`directory`, `namespace`) for PHP's `$directory => $namespace` map.
- The service files (`config/*.php`) and the extension define every service
  upstream defines. The ones this port can also construct
  (`services::run_time_classes()`, adopted by the bundle's `build()`) are
  the registry, the clients, the document managers with their configuration,
  configurator, mapping drivers and event manager, the repository factory,
  the value resolver, the cache warmers, the command logger registry and the
  two schema commands.
- Service definitions only, with no Rust class behind them: the form type
  and guesser, the unique validator, the data collector, the stopwatch
  logger, the fixtures loader and the `cache:clear-metadata`,
  `mapping:info`, `query`, `generate:*`, `fixtures:load`, `schema:shard`,
  `schema:update` and `encryption:*` commands.
- What the ODM port lacks: `setMetadataCache()` is accepted and not used;
  enabled filters, a persistent collection factory, client-side encryption
  and XML mappings are errors when the service is built. GridFS repositories
  are not supported.
- The MongoDB library port has no command monitoring: the command loggers
  can be registered and log nothing.
- No proxy, hydrator or collection classes are generated. The cache warmers
  load the metadata of all documents and write nothing, and there is no
  proxy autoloader.
- `ManagerRegistry` resets a manager by removing the built service: the next
  `get()` builds a new one (PHP resets the lazy object in place).
- A repository service is an ODM `DocumentRepository` of the repository
  class (`RepositoryObject`), and `#[MapDocument]` is the bridge's
  `MapEntity`: Rust has no subclasses.
- A custom type class needs its Rust type
  (`manager_configurator::register_type_class()`).
- The security `entity` user provider is not added: symfony-rs's
  `SecurityExtension` cannot be reached from another bundle yet.

## Tests

A row is `ported` when the whole upstream test is. Tests whose name does not
start with `test` are this port's own. `tests/data/*.json` is recorded from
PHP by `scripts/record.sh`: the configuration, the container the extension
builds, the order of `DoctrineMongoDBMappingsPass`'s mappings, a
FrameworkBundle kernel configured as zenstruck/foundry's, with the output of its
schema commands on a MongoDB server, and a kernel with this bundle and
DoctrineBundle, in both orders, which connects to no server.

`XmlMongoDBExtensionTest` is n/a: Symfony 8 has no DI `XmlFileLoader`.

Pending, and why:

- `DoctrineMongoDBExtensionTest`:
  `testTransactionalFlushConfigurationWhenNotSupported` and
  `testAutoEncryptionMinimumODMVersion` are skipped by PHP with the pinned
  ODM; `testEncryptionCommands` and three `testAutoEncryption*` rows need the
  ODM's encryption.
- The cache warmers' `testWarmerExecuted` and `testWarmerNotExecuted` mock
  the generators of the files this port has not.
- `ServiceRepositoryTest`'s `testRepositoryServiceWiring` has a GridFS
  repository.
- `DocumentValueResolverFunctionalTest`, `FixtureIntegrationTest`, and the
  form, validator, data collector, stopwatch, XML driver and other command
  tests: zenstruck/foundry's tests do not use these parts.

## Checks

There is no hosted CI. Run every gate locally, from any directory:

```sh
python scripts/port_check.py
```

It runs `cargo +nightly fmt --check` (rustfmt.toml has nightly-only options),
clippy with `-D warnings` with and without `--all-features`,
`cargo test --workspace --all-features`, the script tests and the sources,
parity and classes checks. It reuses `dev_check.py full`. Every check runs
even after a failure; the failures are listed at the end.

The tests that need a server, as upstream's functional tests do, read
`MONGODB_URI` (upstream's variable) and are skipped without it. To run them,
start a MongoDB container on a Docker network and point `MONGODB_URI` at it:

```sh
docker network create mongo-test
docker run -d --rm --name mongo-test --network mongo-test mongo:7.0
# run the checks in a container on the same network, with
# MONGODB_URI=mongodb://mongo-test:27017/
docker rm -f mongo-test && docker network rm mongo-test
```

A skipped test prints `skipped: MONGODB_URI is not set`, and cargo still lists it as
passed: only a run with a server checks these tests.

Not affiliated with or endorsed by the Doctrine Project. See LICENSE and LICENSE-UPSTREAM for copyright and license notices.
