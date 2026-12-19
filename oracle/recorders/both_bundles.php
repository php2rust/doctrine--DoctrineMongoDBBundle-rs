<?php
// A kernel with FrameworkBundle, DoctrineBundle and DoctrineMongoDBBundle,
// in both orders of the last two, on the Composer install of
// oracle/both_bundles/composer.json (scripts/record.sh both_bundles). Both
// bundles define services of the same classes (MappingDriverChain,
// ContainerAwareEventManager, ...). The entity manager is on an
// in-memory SQLite database and maps nothing; the document manager maps
// upstream's tests/Fixtures/FooBundle/Document. Neither connects.
//
// Records:
// - "versions", "dev", "platform" and "classes": as recorders/kernel.php;
// - "orders": for each order, [the bundles' names, services, shared,
//   calls], with services [id, class of $container->get($id)], shared
//   whether each manager's getEventManager() is its event manager service,
//   and calls the listener methods called when the entity manager's, then
//   the document manager's event manager dispatches "ormEvent" and
//   "odmEvent".
//
// Output: crates/mongodb-odm-bundle/tests/data/both_bundles.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require '/oracle/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Doctrine\Bundle\DoctrineBundle\DoctrineBundle;
use Doctrine\Bundle\MongoDBBundle\DoctrineMongoDBBundle;
use Psr\Log\NullLogger;
use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\HttpKernel\Kernel;

const UPSTREAM = '/work/upstream/doctrine/mongodb-odm-bundle';
const KERNEL_DIR = '/tmp/mongodb-odm-bundle-both';

// composer.json's autoload-dev
spl_autoload_register(static function (string $class): void {
    $prefix = 'Doctrine\\Bundle\\MongoDBBundle\\Tests\\';
    if (str_starts_with($class, $prefix)) {
        $file = UPSTREAM.'/tests/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});

$root = static fn (string $s): string => str_replace(
    ['/oracle/vendor', UPSTREAM, KERNEL_DIR],
    ['ROOT/vendor', 'ROOT/project', 'ROOT/kernel'],
    $s,
);

class Listener
{
    /** @var list<string> */
    public static array $calls = [];

    public function ormEvent(): void
    {
        self::$calls[] = __FUNCTION__;
    }

    public function odmEvent(): void
    {
        self::$calls[] = __FUNCTION__;
    }
}

class TestKernel extends Kernel
{
    /** @param list<class-string> $doctrineBundles */
    public function __construct(private array $doctrineBundles, private string $dir)
    {
        // The environment is part of the container's class name.
        parent::__construct('test'.$dir, true);
    }

    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
        foreach ($this->doctrineBundles as $bundle) {
            yield new $bundle();
        }
    }

    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
        $loader->load(static function (ContainerBuilder $c): void {
            $c->loadFromExtension('framework', [
                'http_method_override' => false,
                'secret' => 'S3CRET',
                'test' => true,
            ]);
            $c->loadFromExtension('doctrine', [
                'dbal' => ['driver' => 'pdo_sqlite', 'memory' => true],
                'orm' => [],
            ]);
            $c->loadFromExtension('doctrine_mongodb', [
                'connections' => ['default' => ['server' => 'mongodb://localhost:27017']],
                'default_database' => 'mongo',
                'document_managers' => ['default' => [
                    'auto_mapping' => true,
                    'mappings' => ['Document' => [
                        'is_bundle' => false,
                        'type' => 'attribute',
                        'dir' => UPSTREAM.'/tests/Fixtures/FooBundle/Document',
                        'prefix' => 'Doctrine\Bundle\MongoDBBundle\Tests\Fixtures\FooBundle\Document',
                        'alias' => 'Document',
                    ]],
                ]],
            ]);
            $c->register('logger', NullLogger::class);
            $c->register('orm_listener', Listener::class)->addTag('doctrine.event_listener', ['event' => 'ormEvent']);
            $c->register('odm_listener', Listener::class)->addTag('doctrine_mongodb.odm.event_listener', ['event' => 'odmEvent']);
        });
    }

    public function getProjectDir(): string
    {
        return KERNEL_DIR.$this->dir;
    }
}

$orders = [];
foreach ([[DoctrineBundle::class, DoctrineMongoDBBundle::class], [DoctrineMongoDBBundle::class, DoctrineBundle::class]] as $i => $bundles) {
    mkdir(KERNEL_DIR.$i);
    $kernel = new TestKernel($bundles, (string) $i);
    $kernel->boot();
    $container = $kernel->getContainer()->get('test.service_container');

    $services = [];
    foreach ([
        'doctrine',
        'doctrine.orm.default_entity_manager',
        'doctrine.orm.default_metadata_driver',
        'doctrine.dbal.default_connection.event_manager',
        'doctrine_mongodb',
        'doctrine_mongodb.odm.default_document_manager',
        'doctrine_mongodb.odm.default_metadata_driver',
        'doctrine_mongodb.odm.default_connection.event_manager',
    ] as $id) {
        try {
            $services[] = [$id, get_class($container->get($id))];
        } catch (\Throwable $e) {
            $services[] = [$id, ['throws', $e::class, $e->getMessage()]];
        }
    }

    $em = $container->get('doctrine')->getManager();
    $dm = $container->get('doctrine_mongodb')->getManager();
    $shared = [
        $em->getEventManager() === $container->get('doctrine.dbal.default_connection.event_manager'),
        $dm->getEventManager() === $container->get('doctrine_mongodb.odm.default_connection.event_manager'),
    ];
    $calls = [];
    foreach ([$em, $dm] as $manager) {
        Listener::$calls = [];
        $manager->getEventManager()->dispatchEvent('ormEvent');
        $manager->getEventManager()->dispatchEvent('odmEvent');
        $calls[] = Listener::$calls;
    }
    $orders[] = [array_map(static fn (string $c): string => substr(strrchr($c, '\\'), 1), $bundles), $services, $shared, $calls];
    $kernel->shutdown();
}

$versions = [];
$dev = [];
foreach (InstalledVersions::getAllRawData() as $data) {
    foreach ($data['versions'] as $packageName => $package) {
        $versions[$packageName] = $package['version'] ?? null;
        if ($package['dev_requirement'] ?? false) {
            $dev[] = $packageName;
        }
    }
}
ksort($versions);
sort($dev);

$ciphers = [];
foreach (get_defined_constants() as $constant => $value) {
    if (str_starts_with($constant, 'OPENSSL_CIPHER_')) {
        $ciphers[$constant] = $value;
    }
}
$platform = ['extensions' => get_loaded_extensions(), 'openssl_ciphers' => $ciphers];

$json = static fn (mixed $value): string => json_encode($value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR);
foreach (['versions' => $versions, 'dev' => $dev, 'platform' => $platform, 'orders' => $orders] as $key => $value) {
    echo 'versions' === $key ? '{' : '', $json($key), ': ', $json($value), ",\n";
}
echo '"classes": [', "\n", implode(",\n", array_map($json, declared_classes($root))), "\n]}\n";
