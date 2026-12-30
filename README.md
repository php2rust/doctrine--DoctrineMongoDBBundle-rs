<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# doctrine--DoctrineMongoDBBundle-rs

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

An unofficial Rust port of [doctrine/mongodb-odm-bundle](https://github.com/doctrine/DoctrineMongoDBBundle) 5.6.3 (DoctrineMongoDBBundle), the Symfony bundle of the Doctrine MongoDB ODM: the `doctrine_mongodb` configuration and the services it defines, the registry, the repositories as services, the console commands, the fixtures, the form type and its guesser, the `Unique` constraint, the value resolver, the command loggers and the profiler's data collector and panel. It builds on [php2rust/symfony--symfony-rs](https://github.com/php2rust/symfony--symfony-rs) and on [php2rust/doctrine--mongodb-odm-rs](https://github.com/php2rust/doctrine--mongodb-odm-rs). The upstream revision is pinned in `parity/packages.tsv`; `parity/classes/` lists every upstream file and whether it is ported.

## Status

| Package | Tests | Ported | n/a | Pending |
|---|---:|---:|---:|---:|
| doctrine/mongodb-odm-bundle | 110 | 94 | 16 | 0 |
| **Total** | 110 | 94 | 16 | 0 |

## Differences from upstream

[docs/differences.md](docs/differences.md) lists the differences from PHP, each with its
reason and its test.

## Tests

- Tests whose name starts with `test` are upstream's. The others are this port's own.
- `tests/data/*.json` is recorded from PHP by `scripts/record.sh`: the configuration, the
  container that the extension builds, the order of `DoctrineMongoDBMappingsPass`'s
  mappings, and a kernel with FrameworkBundle, with the output of the schema commands on a
  MongoDB server and the classes that PHP declared.
- `parity/doctrine/mongodb-odm-bundle.tsv` has one line for each upstream test, with the
  reason when it is not ported: Symfony 8 has no XML loader for services, and PHP skips two
  tests with the pinned ODM.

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
