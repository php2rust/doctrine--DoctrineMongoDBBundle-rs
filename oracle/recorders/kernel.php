<?php
// A FrameworkBundle + DoctrineMongoDBBundle kernel, configured as
// zenstruck/foundry's tests/Fixture/FoundryTestKernel.php configures them
// (mapping upstream's tests/Fixtures/FooBundle/Document), on the oracle's
// Composer install and a MongoDB server (scripts/record.sh kernel).
//
// Records:
// - "versions": vendor/composer/installed.php's versions (package name to
//   normalized version, null for a package only provided or replaced)
//   and "dev": the packages only the root's require-dev reaches;
// - "platform": what FrameworkExtension asks of PHP: the loaded
//   extensions and the OPENSSL_CIPHER_* constants;
// - "services": [id, class of $container->get($id)];
// - "commands": [input, exit code, output] of the schema commands, as
//   Foundry's MongoResetter runs them;
// - "repository": the class of the document's repository, and what
//   persist(), flush() and find() gave;
// - "classes": every class PHP declared afterwards (lib/declared_classes.php).
//
// Paths are written from ROOT: the vendor directory is ROOT/vendor and
// upstream's package ROOT/project.
//
// Output: crates/mongodb-odm-bundle/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require '/oracle/vendor/autoload.php';
require __DIR__.'/lib/declared_classes.php';

use Composer\InstalledVersions;
use Doctrine\Bundle\MongoDBBundle\DoctrineMongoDBBundle;
use Doctrine\Bundle\MongoDBBundle\Tests\Fixtures\FooBundle\Document\User;
use Doctrine\ODM\MongoDB\DocumentManager;
use Psr\Log\NullLogger;
use Symfony\Bundle\FrameworkBundle\Console\Application;
use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\Console\Input\StringInput;
use Symfony\Component\Console\Output\BufferedOutput;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\HttpKernel\Kernel;

const UPSTREAM = '/work/upstream/doctrine/mongodb-odm-bundle';
const KERNEL_DIR = '/tmp/mongodb-odm-bundle-kernel';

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

class TestKernel extends Kernel
{
    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
        yield new DoctrineMongoDBBundle();
    }

    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
        $loader->load(static function (ContainerBuilder $c): void {
            $c->loadFromExtension('framework', [
                'http_method_override' => false,
                'secret' => 'S3CRET',
                'test' => true,
            ]);
            $c->loadFromExtension('doctrine_mongodb', [
                'connections' => ['default' => ['server' => '%env(resolve:MONGODB_URI)%']],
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
        });
    }

    public function getProjectDir(): string
    {
        return KERNEL_DIR;
    }
}

/** The framework options of upstream's test kernels. */
class RouterKernel extends TestKernel
{
    public function registerContainerConfiguration(LoaderInterface $loader): void
    {
        parent::registerContainerConfiguration($loader);
        $loader->load(static function (ContainerBuilder $c): void {
            $c->loadFromExtension('framework', ['router' => ['resource' => 'kernel::loadRoutes', 'utf8' => false]]);
        });
    }
}

mkdir(KERNEL_DIR);
$kernel = new TestKernel('test', true);
$kernel->boot();
$container = $kernel->getContainer()->get('test.service_container');

$services = [];
foreach (['doctrine_mongodb', 'doctrine_mongodb.odm.document_manager', DocumentManager::class, 'doctrine_mongodb.odm.default_connection', 'doctrine_mongodb.odm.default_configuration', 'doctrine_mongodb.odm.event_manager'] as $id) {
    try {
        $services[] = [$id, get_class($container->get($id))];
    } catch (\Throwable $e) {
        $services[] = [$id, ['throws', $e::class, $e->getMessage()]];
    }
}

$application = new Application($kernel);
$application->setAutoExit(false);
$commands = [];
foreach ([
    'doctrine:mongodb:schema:drop --dm=default',
    'doctrine:mongodb:schema:create --dm=default',
    'doctrine:mongodb:schema:create --dm=default --collection',
    'doctrine:mongodb:schema:drop',
    'doctrine:mongodb:schema:create --dm=nope',
    'doctrine:mongodb:schema:create --help',
    'doctrine:mongodb:schema:drop --help',
] as $input) {
    $output = new BufferedOutput();
    $code = $application->run(new StringInput($input), $output);
    $commands[] = [$input, $code, $output->fetch()];
}

$dm = $container->get('doctrine_mongodb')->getManager();
$dm->persist(new User('user-identifier'));
$dm->flush();
$dm->clear();
$repository = $dm->getRepository(User::class);
$found = [get_class($repository), $repository->find('user-identifier')?->getId()];
$kernel->shutdown();

// Upstream's test kernels configure the router: declare its classes too.
$router = new RouterKernel('test_router', true);
$router->boot();
$router->shutdown();
// And what those kernels load besides: the default logger, and the classes
// and interfaces that their fixtures extend.
foreach ([Symfony\Component\HttpKernel\Log\Logger::class, Doctrine\Bundle\MongoDBBundle\Fixture\Fixture::class, Doctrine\Bundle\MongoDBBundle\Fixture\FixtureGroupInterface::class, Doctrine\Common\DataFixtures\DependentFixtureInterface::class] as $class) {
    class_exists($class) || interface_exists($class);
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
foreach (['versions' => $versions, 'dev' => $dev, 'platform' => $platform, 'services' => $services, 'commands' => $commands, 'repository' => $found] as $key => $value) {
    echo 'versions' === $key ? '{' : '', $json($key), ': ', $json($value), ",\n";
}
echo '"classes": [', "\n", implode(",\n", array_map($json, declared_classes($root))), "\n]}\n";
