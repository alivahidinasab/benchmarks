# Shared by check.sh and run.sh. Needs Docker, bash and GNU date.
set -euo pipefail
export MSYS_NO_PATHCONV=1           # Git Bash on Windows: don't rewrite container paths

VARIANTS=${VARIANTS:-"dotnet-default rust-default dotnet-tuned rust-tuned dotnet-aot-tuned"}
CONNS=${CONNS:-64}
RATE=${RATE:-2000}                  # fixed-rate phase, requests per second
APP_CPUS=${APP_CPUS:-0-1}           # 2 CPUs and 512 MB, like a small Kubernetes pod
APP_MEM=${APP_MEM:-512m}
DB_CPUS=${DB_CPUS:-2-4}
LOAD_CPUS=${LOAD_CPUS:-5-7}

P=claims-bench                      # prefix of every container, image and network
HOSTDIR=$(pwd -W 2>/dev/null || pwd)

cleanup() { docker rm -f $P-load $P-app $P-net $P-db >/dev/null 2>&1 || true; }
trap cleanup EXIT
cleanup
docker network inspect $P >/dev/null 2>&1 || docker network create $P >/dev/null

path_of() { [ "$1" = validate ] && echo /claims/validate || echo /claims; }

load() {  # load <cpus> <oha arguments>
  local cpus=$1; shift
  docker run --rm --name $P-load --network $P --cpuset-cpus "$cpus" -v "$HOSTDIR/load:/load:ro" \
    ghcr.io/hatoo/oha --no-tui --output-format json -m POST -T application/json -D /load/claim.json "$@"
}

start_db() {
  docker run -d --name $P-db --network $P --network-alias db --cpuset-cpus "$DB_CPUS" -m 2g $P-pg >/dev/null
  until docker exec $P-db pg_isready -q -h 127.0.0.1 -U bench -d claims; do sleep 0.3; done
}

# Prints the startup time in ms: container start until the first HTTP 200 on /health. A holder container
# owns the network namespace and polls 127.0.0.1 in a tight loop, so no Docker DNS or network attach time
# is counted. Both timestamps come from the same (VM) clock.
start_app() {
  docker run -d --name $P-net --network $P --network-alias app --cpuset-cpus "$LOAD_CPUS" debian:trixie-slim \
    bash -c 'until exec 3<>/dev/tcp/127.0.0.1/8080 && printf "GET /health HTTP/1.0\r\n\r\n" >&3 && head -1 <&3 | grep -q " 200"; do exec 3<&-; done 2>/dev/null
             date +%s%N > /tmp/ready; sleep infinity' >/dev/null
  docker create --name $P-app --network container:$P-net --cpuset-cpus "$APP_CPUS" -m "$APP_MEM" "$P-$1" >/dev/null
  docker start $P-app >/dev/null
  until docker exec $P-net test -f /tmp/ready; do sleep 0.2; done
  local started ready
  started=$(date -d "$(docker inspect -f '{{.State.StartedAt}}' $P-app)" +%s%N)
  ready=$(docker exec $P-net cat /tmp/ready)
  echo $(( (ready - started) / 1000000 ))
}
