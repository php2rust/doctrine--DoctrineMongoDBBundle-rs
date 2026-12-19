<?php
// DoctrineMongoDBExtension and DoctrineMongoDBBundle on the oracle's
// Composer install (scripts/record.sh extension).
//
// Each case builds a container as DoctrineMongoDBExtensionTest::getContainer()
// does (kernel parameters, no bundles), with kernel.project_dir =
// /work/crates/mongodb-odm-bundle/tests/data, and records it, or the
// exception:
// - "load": DoctrineMongoDBExtension::load() with the configs only;
// - "compile": DoctrineMongoDBBundle::build(), load(), then compile() with
//   ResolveChildDefinitionsPass as the only optimization pass and no
//   removing passes.
//
// Records:
// - "versions": the installed versions the extension asks Composer about;
// - "cases": [name, mode, debug, configs (lib/typed.php), outcome]; the
//   outcome is the container (definitions, aliases and parameters, as
//   lib/dump.php writes them) or ["throws", class, message];
// - "classes": what PHP's reflection says of the classes the port names
//   (every quoted class name in crates/mongodb-odm-bundle/src) and their
//   ancestors, in the form of symfony_dependency_injection::recorded_classes.
//   A class that is not installed is left out: class_exists() is false.
//
// Output: crates/mongodb-odm-bundle/tests/data/extension.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require '/oracle/vendor/autoload.php';
require __DIR__.'/lib/typed.php';
require __DIR__.'/lib/dump.php';
require __DIR__.'/lib/extension.php';

use Symfony\Component\Cache\Adapter\ArrayAdapter;

$base = ['connections' => ['default' => []], 'document_managers' => ['default' => []]];
$mapping = ['is_bundle' => false, 'type' => 'attribute', 'dir' => '%kernel.project_dir%', 'prefix' => 'App\Document', 'alias' => 'App'];
$manager = static fn (array $manager): array => [['connections' => ['default' => []], 'document_managers' => ['default' => $manager]]];
$encryption = static fn (array $autoEncryption): array => [['connections' => ['default' => ['autoEncryption' => $autoEncryption]], 'document_managers' => ['default' => []]]];

// zenstruck/foundry's tests/Fixture/FoundryTestKernel.php, with the mapping
// directory of this install.
$foundry = [
    'connections' => ['default' => ['server' => 'mongodb://mongo:27017', 'options' => []]],
    'default_database' => 'mongo',
    'document_managers' => ['default' => ['auto_mapping' => true, 'mappings' => ['Document' => $mapping]]],
];

// [mode, debug, configs]
$cases = [
    'default' => ['load', false, [$base]],
    'default debug' => ['load', true, [$base]],
    'default compiled' => ['compile', false, [$base]],
    'foundry' => ['load', false, [$foundry]],
    'foundry compiled' => ['compile', false, [$foundry]],
    'foundry debug compiled' => ['compile', true, [$foundry]],
    'connection options' => ['load', false, [['default_database' => 'db', 'connections' => ['default' => [
        'server' => 'mongodb://a:1',
        'options' => ['username' => 'u', 'password' => 'p', 'db' => 'auth', 'connectTimeoutMS' => 5, 'readPreference' => 'nearest', 'readPreferenceTags' => [['dc' => 'x'], []], 'replicaSet' => 'rs'],
        'driver_options' => ['context' => 'ctx'],
    ]], 'document_managers' => ['default' => []]]]],
    'two managers' => ['load', false, [['default_connection' => 'b', 'default_document_manager' => 'm2', 'connections' => ['a' => ['server' => 'mongodb://a'], 'b' => []], 'document_managers' => [
        'm1' => ['connection' => 'a', 'database' => 'd1', 'logging' => true, 'mappings' => ['M' => $mapping]],
        'm2' => ['profiler' => ['enabled' => true, 'pretty' => true]],
    ]]]],
    'two managers compiled' => ['compile', false, [['connections' => ['a' => [], 'b' => []], 'document_managers' => ['m1' => ['connection' => 'a'], 'm2' => ['connection' => 'b']]]]],
    'manager options' => ['load', false, $manager(['default_document_repository_class' => 'Doctrine\ODM\MongoDB\Repository\DocumentRepository', 'repository_factory' => 'rf', 'persistent_collection_factory' => 'pcf', 'use_transactional_flush' => true, 'filters' => ['a' => 'App\A', 'b' => ['class' => 'App\B', 'enabled' => true, 'parameters' => ['x' => [1]]]]])],
    'cache apcu' => ['load', false, $manager(['metadata_cache_driver' => 'apcu'])],
    'cache memcached' => ['load', false, $manager(['metadata_cache_driver' => ['type' => 'memcached', 'class' => 'Symfony\Component\Cache\Adapter\MemcachedAdapter', 'host' => 'localhost', 'port' => 11211, 'instance_class' => 'Memcached']])],
    'cache redis' => ['load', false, $manager(['metadata_cache_driver' => ['type' => 'redis', 'host' => 'h']])],
    'cache service' => ['load', false, $manager(['metadata_cache_driver' => ['type' => 'service', 'id' => 'my_pool']])],
    'cache unknown' => ['load', false, $manager(['metadata_cache_driver' => 'nope'])],
    'global options' => ['load', false, [$base + ['proxy_namespace' => 'P', 'auto_generate_proxy_classes' => 1, 'default_commit_options' => ['w' => 'majority'], 'resolve_target_documents' => ['App\I' => 'App\C'], 'types' => ['t' => 'App\T'], 'controller_resolver' => ['auto_mapping' => false]]]],
    'controller resolver disabled' => ['load', false, [$base + ['controller_resolver' => false]]],
    'native lazy false' => ['load', false, [$base + ['enable_native_lazy_objects' => false]]],
    'native lazy true' => ['load', false, [$base + ['enable_native_lazy_objects' => true]]],
    'lazy ghost true' => ['load', false, [$base + ['enable_lazy_ghost_objects' => true, 'enable_native_lazy_objects' => false]]],
    'no lazy' => ['load', false, [$base + ['enable_lazy_ghost_objects' => false, 'enable_native_lazy_objects' => false]]],
    'encryption local' => ['load', false, $encryption(['kmsProvider' => ['type' => 'local', 'key' => 'k'], 'keyVaultNamespace' => 'db.vault', 'keyVaultClient' => 'my_pool', 'extraOptions' => ['cryptSharedLibPath' => '/p']])],
    'encryption empty aws' => ['load', false, $encryption(['kmsProvider' => ['type' => 'aws'], 'masterKey' => ['region' => 'r', 'key' => 'k'], 'tlsOptions' => ['tlsCAFile' => 'f']])],
    'missing mapping dir' => ['load', false, $manager(['mappings' => ['M' => ['dir' => '%kernel.project_dir%/nope'] + $mapping]])],
    'unknown connection' => ['load', false, $manager(['connection' => 'nope'])],
    'unknown bundle' => ['load', false, $manager(['mappings' => ['NopeBundle' => null]])],
    'two configs' => ['load', false, [$base, ['default_database' => 'x', 'connections' => ['other' => []]]]],
    'no managers' => ['load', false, [['connections' => ['default' => []]]]],
    'no configs' => ['load', false, []],
];

echo json_encode([
    'versions' => versions(['doctrine/mongodb-odm-bundle', 'doctrine/mongodb-odm', 'mongodb/mongodb', 'symfony/doctrine-bridge']),
    'cases' => $runCases($cases),
    'classes' => record_classes(class_names([ArrayAdapter::class, 'stdClass', 'Doctrine\ODM\MongoDB\Repository\DocumentRepository'])),
], \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
