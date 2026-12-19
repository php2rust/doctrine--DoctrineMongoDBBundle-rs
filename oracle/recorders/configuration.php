<?php
// DoctrineMongoDBBundle's Configuration tree on the oracle's Composer
// install (scripts/record.sh configuration).
//
// Records:
// - "yaml" and "xml": YamlReferenceDumper's and XmlReferenceDumper's output
//   for the tree;
// - "cases": [name, configs, outcome, deprecations] where the outcome is
//   the processed configuration (lib/typed.php) or ["throws", class,
//   message].
//
// Output: crates/mongodb-odm-bundle/tests/data/configuration.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/oracle/vendor/autoload.php';
require __DIR__.'/lib/typed.php';

use Doctrine\Bundle\MongoDBBundle\DependencyInjection\Configuration;
use Symfony\Component\Config\Definition\Dumper\XmlReferenceDumper;
use Symfony\Component\Config\Definition\Dumper\YamlReferenceDumper;
use Symfony\Component\Config\Definition\Processor;

$options = static fn (array $options): array => [['connections' => ['default' => ['options' => $options]]]];
$encryption = static fn (array $autoEncryption): array => [['connections' => ['default' => ['autoEncryption' => $autoEncryption]]]];
$manager = static fn (array $manager): array => [['connections' => ['default' => []], 'document_managers' => ['default' => $manager]]];

// zenstruck/foundry's tests/Fixture/FoundryTestKernel.php.
$foundry = [
    'connections' => ['default' => ['server' => '%env(resolve:MONGO_URL)%', 'options' => []]],
    'default_database' => 'mongo',
    'document_managers' => ['default' => ['auto_mapping' => true, 'mappings' => [
        'Document' => ['is_bundle' => false, 'type' => 'attribute', 'dir' => '%kernel.project_dir%/tests/Fixture/Document', 'prefix' => 'Zenstruck\Foundry\Tests\Fixture\Document', 'alias' => 'Document'],
        'Model' => ['is_bundle' => false, 'type' => 'attribute', 'dir' => '%kernel.project_dir%/tests/Fixture/Model', 'prefix' => 'Zenstruck\Foundry\Tests\Fixture\Model', 'alias' => 'Model'],
    ]]],
];

$cases = [
    'no configs' => [],
    'empty' => [[]],
    'foundry' => [$foundry],
    'unknown key' => [['nope' => 1]],
    'proxy classes false' => [['auto_generate_proxy_classes' => false]],
    'proxy classes true' => [['auto_generate_proxy_classes' => true]],
    'proxy classes invalid' => [['auto_generate_proxy_classes' => 'x']],
    'hydrator classes' => [['auto_generate_hydrator_classes' => 2]],
    'native lazy false' => [['enable_native_lazy_objects' => false]],
    'native lazy true' => [['enable_native_lazy_objects' => true]],
    'lazy ghost false' => [['enable_lazy_ghost_objects' => false]],
    'lazy ghost true' => [['enable_lazy_ghost_objects' => true]],
    'both lazy' => [['enable_native_lazy_objects' => true, 'enable_lazy_ghost_objects' => true]],
    'namespaces' => [['proxy_namespace' => 'A', 'hydrator-namespace' => 'B', 'persistent_collection_namespace' => 'C']],
    'default_commit_options' => [['default_commit_options' => ['j' => true, 'timeout' => 5, 'w' => 1, 'wtimeout' => 3]]],
    'default_commit_options deprecated' => [['default_commit_options' => ['fsync' => true, 'safe' => true]]],
    'connection null' => [['connections' => ['default' => null]]],
    'connection server' => [['connections' => ['a' => ['server' => 'mongodb://a'], 'b' => []]]],
    'connection xml' => [['connection' => ['server' => 'mongodb://a', 'id' => 'x']]],
    'options names' => $options(['username' => null, 'password' => null, 'db' => 'd', 'readPreference' => 'nearest', 'w' => 2]),
    'options readPreference invalid' => $options(['readPreference' => 'x']),
    'options readPreferenceTags' => $options(['readPreferenceTags' => [['dc' => 'east'], []]]),
    'options readPreferenceTags xml' => $options(['readPreferenceTag' => [['dc' => 'east'], []]]),
    'options replicaSet null' => $options(['replicaSet' => null]),
    'options replicaSet true' => $options(['replicaSet' => true]),
    'options replicaSet false' => $options(['replicaSet' => false]),
    'options unknown' => $options(['nope' => 1]),
    'driver options' => [['connections' => ['default' => ['driver_options' => ['context' => 'ctx']]]]],
    'encryption empty' => $encryption([]),
    'encryption local' => $encryption(['kmsProvider' => ['type' => 'local', 'key' => 'k'], 'keyVaultNamespace' => 'a.b']),
    'encryption unknown type' => $encryption(['kmsProvider' => ['type' => 'nope']]),
    'encryption map json' => $encryption(['kmsProvider' => ['type' => 'local', 'key' => 'k'], 'encryptedFieldsMap' => '{"a.b": {"fields": [{"path": "p", "bsonType": "int"}]}}']),
    'encryption map bad json' => $encryption(['kmsProvider' => ['type' => 'local', 'key' => 'k'], 'encryptedFieldsMap' => '{nope']),
    'encryption schema map' => $encryption(['kmsProvider' => ['type' => 'aws'], 'schemaMap' => ['a.b' => ['bsonType' => 'object']]]),
    'encryption both maps' => $encryption(['kmsProvider' => ['type' => 'aws'], 'schemaMap' => ['a' => ['b' => 1]], 'encryptedFieldsMap' => ['a.b' => ['fields' => [['path' => 'p', 'bsonType' => 'int']]]]]),
    'encryption tls' => $encryption(['kmsProvider' => ['type' => 'kmip', 'endpoint' => 'e'], 'tlsOptions' => ['tlsCAFile' => 'f'], 'extraOptions' => ['cryptSharedLibPath' => 'p']]),
    'manager empty' => $manager([]),
    'manager null' => [['document_managers' => ['default' => null]]],
    'manager xml' => [['document_manager' => ['id' => 'x', 'connection' => 'c']]],
    'manager logging' => $manager(['logging' => true, 'profiler' => false]),
    'manager profiler' => $manager(['profiler' => ['enabled' => true, 'pretty' => true]]),
    'manager filters' => $manager(['filters' => ['a' => 'App\A', 'b' => ['class' => 'App\B', 'enabled' => true, 'parameters' => ['x' => [1], 'y' => '{"a":1}']]]]),
    'manager filters xml' => $manager(['filter' => [['name' => 'a', 'class' => 'App\A', 'parameter' => [['name' => 'p', 'value' => '[1,2]']]]]]),
    'manager filter without class' => $manager(['filters' => ['a' => []]]),
    'manager cache' => $manager(['metadata_cache_driver' => 'apcu']),
    'manager cache service' => $manager(['metadata_cache_driver' => ['type' => 'service', 'id' => 'x']]),
    'manager mappings' => $manager(['mappings' => ['A' => 'attribute', 'B' => null, 'C' => false, 'D' => ['type' => 'xml', 'dir' => '/d', 'prefix' => 'App', 'is_bundle' => false]]]),
    'manager repository' => $manager(['default_document_repository_class' => 'App\R', 'default_gridfs_repository_class' => 'App\G', 'repository_factory' => 'rf', 'persistent_collection_factory' => 'pcf', 'use_transactional_flush' => true]),
    'resolve target documents' => [['resolve_target_documents' => ['App\I' => 'App\C']]],
    'resolve target documents xml' => [['resolve_target_document' => [['interface' => 'App\I', 'value' => 'App\C']]]],
    'types' => [['types' => ['a' => 'App\A', 'b' => ['class' => 'App\B']]]],
    'type without class' => [['types' => ['a' => []]]],
    'controller resolver' => [['controller_resolver' => ['auto_mapping' => false]]],
    'controller resolver false' => [['controller_resolver' => false]],
    'merge' => [['default_database' => 'a', 'types' => ['a' => 'App\A']], ['default_database' => 'b', 'types' => ['b' => 'App\B']]],
];

$processor = new Processor();
$deprecations = [];
set_error_handler(static function (int $type, string $message) use (&$deprecations) {
    if (\E_USER_DEPRECATED === $type || \E_DEPRECATED === $type) {
        $deprecations[] = $message;

        return true;
    }

    return false;
});

$recorded = [];
foreach ($cases as $name => $configs) {
    $deprecations = [];
    $outcome = typed_call(static fn () => $processor->processConfiguration(new Configuration(), $configs));
    $recorded[] = [$name, typed_value($configs), $outcome, $deprecations];
}
restore_error_handler();

echo json_encode([
    'yaml' => base64_encode((new YamlReferenceDumper())->dump(new Configuration())),
    'xml' => base64_encode((new XmlReferenceDumper())->dump(new Configuration())),
    'cases' => $recorded,
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
