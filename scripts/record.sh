#!/usr/bin/env bash
# Record vectors from real PHP (the oracle) for the Rust tests.
#
#   scripts/record.sh TARGET
#
# Each target runs oracle/recorders/<target>.php in the oracle image
# (oracle/Dockerfile: PHP 8.4.27 with ext-mongodb 2.6.0) and writes its
# JSON under crates/mongodb-odm-bundle/tests/data/. The recorders load
# doctrine/mongodb-odm-bundle and its dependencies
# from a Composer install of oracle/composer.json, made in
# upstream/oracle-vendor/ with the composer:2 image on first use. Recorders
# that talk to a server get MONGODB_URI, a mongo:7.0 container started on a
# private Docker network for the run and removed after it. The both_bundles
# target uses its own install, of oracle/both_bundles/composer.json, in
# upstream/oracle-vendor-both/.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export MSYS_NO_PATHCONV=1

docker=${DOCKER:-docker}
data=crates/mongodb-odm-bundle/tests/data
vendor=upstream/oracle-vendor
composer=oracle/composer.json
image=php2rust-mongodb-odm-bundle-oracle:8.4.27

install() {
    [[ -f $vendor/vendor/autoload.php ]] && return 0
    mkdir -p "$vendor"
    cp "$composer" "$vendor/composer.json"
    $docker run --rm -v "$root/$vendor:/app" -w /app composer:2 \
        install --no-interaction --no-dev --ignore-platform-reqs >&2
}

target=${1:?usage: scripts/record.sh TARGET}
[[ -f oracle/recorders/$target.php ]] || { echo "no recorder oracle/recorders/$target.php" >&2; exit 2; }
if [[ $target == both_bundles ]]; then
    vendor=upstream/oracle-vendor-both
    composer=oracle/both_bundles/composer.json
fi
install
$docker build -q -t "$image" oracle >/dev/null

run=php2rust-mongodb-odm-bundle-record-$$
$docker network create "$run" >/dev/null
cleanup() {
    $docker rm -f "$run-mongo" >/dev/null 2>&1 || true
    $docker network rm "$run" >/dev/null 2>&1 || true
}
trap cleanup EXIT
$docker run -d --rm --name "$run-mongo" --network "$run" --network-alias mongo mongo:7.0 >/dev/null
for _ in $(seq 60); do
    $docker exec "$run-mongo" mongosh --quiet --eval 'db.runCommand({ping: 1}).ok' >/dev/null 2>&1 && break
    sleep 1
done

tmp=$(mktemp)
$docker run --rm --network "$run" -e MONGODB_URI=mongodb://mongo:27017/ \
    -v "$root:/work:ro" -v "$root/$vendor:/oracle:ro" "$image" \
    "oracle/recorders/$target.php" > "$tmp"
python -c 'import json, sys; json.load(sys.stdin.buffer)' < "$tmp"
mkdir -p "$data"
mv "$tmp" "$data/$target.json"
echo "wrote $data/$target.json" >&2
