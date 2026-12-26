# Differences from PHP

This is the complete list of the known differences between
`php2rs-doctrine-mongodb-odm-bundle` and `doctrine/mongodb-odm-bundle` 5.6.3. Each one has
its reason, and the test that fixes the behaviour of the port where there is one. The
differences of the ODM and of the MongoDB library are in their own repositories.

Review: the ported code and tests compared with the PHP source on 2026-12-26. The tests ran
on MongoDB 7.0. Approved by the owner on 2026-12-26.

| No. | In PHP | In this port | Reason | Test |
|---|---|---|---|---|
| 1 | The container makes an object of each class that the application has. | The application gives the Rust code of its own classes: fixtures (`services::fixtures::register_fixture()`), types (`manager_configurator::register_type_class()`), documents, repositories and filters. The bundle gives the code of its own services. | Rust cannot make an object from a string. | `fixture_integration_test.rs`, `service_repository_test.rs`, `container_test.rs` |
| 2 | `ManagerRegistry` resets a manager in place, as a lazy object. | It removes the service. The next `get()` makes a new manager, and an old reference keeps the old manager. | A Rust reference cannot change its object. | `manager_registry_test.rs` |
| 3 | The cache warmers write the proxies, the hydrators and the persistent collections as PHP files. | They make the directory and load the metadata of all documents, in the same generation modes. They write no files, and there is no proxy autoloader. The `generate:*` commands write the same messages, but no files. | The ODM port has no generated classes. | `cache_warmer_test.rs` |
| 4 | The metadata cache is any PSR-6 pool. | It is a pool that keeps Rust objects in memory. A Symfony `ArrayAdapter` becomes such a pool, and other Symfony pools are refused. | The metadata has no serialized form. | `container_test.rs` |
| 5 | A client with `autoEncryption` can encrypt fields. | The configuration, the client options and the commands are the same, but a client with this option gives the error of an extension without libmongocrypt. `encryption:diagnostic` says that libmongocrypt is not there. | libmongocrypt is a separate C library. | `doctrine_mongodb_extension_test.rs`, `diagnostic_command_test.rs` |
| 6 | The command loggers log each command of the process. | They log the commands of the thread that registered them. | A Rust program has many threads and no request (see No. 7 of the port of `mongodb/mongodb`). | None |
| 7 | The stopwatch measures the time of each command. | It has one period for each command, but the period is almost zero. The data collector has the correct time. | The driver gives the events after the command ended (see No. 15 of the port of `mongodb/mongodb`). | `stopwatch_command_logger_test.rs` |
| 8 | `CommandDataCollector::collect()` throws for a command that it cannot convert. | The command is not in the list, but it is in the count and in the time. | `collect()` of the collector interface cannot give an error. | None |
| 9 | The commands put the document manager in the helper set of the application. | They put it in a copy of the helper set. The next command does not see it. | The helper set is shared, and other threads can use it. | `doctrine_odm_command_test.rs` |
| 10 | `ConnectionDiagnostic` selects a server and sends the commands to it. | The commands go through the manager with the read preference `primaryPreferred`. | The Rust driver does not send a command to a selected server. | `diagnostic_command_test.rs` |
| 11 | `Unique` extends `UniqueEntity`, `DocumentType` extends `DoctrineType`, and a service repository extends the repository of the ODM. | `Unique` holds a `UniqueEntity`, and `UniqueValidator` takes a `Unique`. `DocumentType` gives its methods to the type of the bridge. A repository is a `DocumentRepository` that knows its class name. | Rust has no class inheritance. | `unique_test.rs`, `document_type_test.rs`, `service_repository_test.rs` |
| 12 | `#[MapDocument]` is a class with its own constructor. | `argument_resolver::map_document()` makes a `MapEntity` with the resolver of the bundle. | Same reason. | `document_value_resolver_functional_test.rs` |
| 13 | An `expr` of `#[MapDocument]` can call all methods of the repository. | It can call `find`, `findAll`, `findBy`, `findOneBy` and `getClassName`. | The bridge gives the expression an object with only these methods. | `document_value_resolver_functional_test.rs` |
| 14 | This bundle and `DoctrineBundle` use the same `ExpressionLanguage` class. | Register `DoctrineBundle` before this bundle. Its resolver does not take the service of this bundle. | The first bundle gives the class its Rust code. | None |
| 15 | `DoctrineMongoDBMappingsPass` takes maps of a directory to a namespace. | Its functions take `MappedNamespace` values (`directory`, `namespace`). | The names say which string is which. | `doctrine_mongodb_mappings_pass_test.rs` |
| 16 | The security user provider, the subscriber of Messenger and the profiler panel are used when their packages are installed. | They are the features `security-bundle`, `messenger` and `web-profiler`. | A Rust program chooses its dependencies when it is built. | `security_test.rs`, `messenger_test.rs`, `profiler_panel_test.rs` |
| 17 | The menu of the profiler panel has a PNG image. | It has the SVG icon of the toolbar. | The repository keeps no binary files, and the PNG is in the template as base64 text. | `profiler_panel_test.rs` |
| 18 | The configuration can be an XML file (`config/schema`), with Symfony 7. | It cannot. The tests of `XmlMongoDBExtensionTest` are not ported. | Symfony 8 has no XML loader for services. | None |
