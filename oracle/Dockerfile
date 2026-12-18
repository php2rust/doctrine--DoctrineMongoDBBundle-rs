# The PHP oracle: PHP 8.4.27, the version the other php2rust ports record
# with, and ext-mongodb 2.6.0, which mongodb/mongodb 2.6.0 (under the ODM) runs on.
# Recording and comparison only; never deployed.
FROM php:8.4.27-cli-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends libssl-dev pkg-config \
    && pecl install mongodb-2.6.0 \
    && docker-php-ext-enable mongodb \
    && rm -rf /var/lib/apt/lists/* /tmp/pear

# /work is this repository (read-only); the recorders load the packages
# from the Composer install of oracle/composer.json in /oracle
# (scripts/record.sh makes it in upstream/oracle-vendor/).
WORKDIR /work
ENTRYPOINT ["php", "-d", "display_errors=stderr"]
