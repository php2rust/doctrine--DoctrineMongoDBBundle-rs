<?php
// DoctrineMongoDBMappingsPass's factories with a map, in both orders:
// directory => namespace (its docblock) and namespace => directory
// (scripts/record.sh mappings_pass).
//
// Records, per case: the factory, the order, the addDriver() calls the pass
// adds to the chain driver's definition ([driver class, [locator class, map,
// extension]], namespace), and the collection that the mapped class gets
// from the chain driver service of the compiled container, or ["throws",
// class, message].
//
// Output: crates/mongodb-odm-bundle/tests/data/mappings_pass.json

namespace App\Document {
    class Article
    {
        public $id;
    }
}

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
    require '/oracle/vendor/autoload.php';

    use App\Document\Article;
    use Doctrine\Bundle\MongoDBBundle\DependencyInjection\Compiler\DoctrineMongoDBMappingsPass as Pass;
    use Doctrine\ODM\MongoDB\Mapping\ClassMetadata;
    use Doctrine\Persistence\Mapping\Driver\MappingDriverChain;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\Definition;

    const DIR = '/tmp/mappings';

    function pairs(array $map): array
    {
        return array_map(null, array_keys($map), array_values($map));
    }

    function outcome(Pass $pass): array
    {
        $container = new ContainerBuilder();
        $container->setParameter('doctrine_mongodb.odm.default_document_manager', 'default');
        $id = 'doctrine_mongodb.odm.default_metadata_driver';
        $chain = $container->register($id, MappingDriverChain::class)->setPublic(true);
        $pass->process($container);
        $calls = array_map(static function (array $call): array {
            [$driver, $namespace] = $call[1];
            $locator = $driver->getArgument(0);
            assert($driver instanceof Definition && $locator instanceof Definition);

            return [$call[0], $driver->getClass(), $locator->getClass(), pairs($locator->getArgument(0)), $locator->getArgument(1), $namespace];
        }, $chain->getMethodCalls());
        $container->compile();

        try {
            $metadata = new ClassMetadata(Article::class);
            $container->get($id)->loadMetadataForClass(Article::class, $metadata);
            $collection = $metadata->getCollection();
        } catch (Throwable $e) {
            $collection = ['throws', $e::class, $e->getMessage()];
        }

        return ['calls' => $calls, 'collection' => $collection];
    }

    mkdir(DIR);
    file_put_contents(DIR.'/Article.mongodb.xml', <<<'XML'
        <?xml version="1.0" encoding="UTF-8"?>
        <doctrine-mongo-mapping xmlns="http://doctrine-project.org/schemas/odm/doctrine-mongo-mapping">
            <document name="App\Document\Article" collection="from_file"><id/></document>
        </doctrine-mongo-mapping>
        XML);
    file_put_contents(DIR.'/Article.php', '<?php $metadata->setCollection("from_file");');

    $maps = [
        'directory => namespace' => [DIR => 'App\Document', '/other' => 'App\Other'],
        'namespace => directory' => ['App\Document' => DIR, 'App\Other' => '/other'],
    ];
    $cases = [];
    foreach ($maps as $order => $map) {
        $cases[] = ['xml', $order, pairs($map), outcome(Pass::createXmlMappingDriver($map, []))];
        $cases[] = ['php', $order, pairs($map), outcome(Pass::createPhpMappingDriver($map))];
    }

    echo json_encode(['cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
}
