#!/usr/bin/env bash
# Runs the whole benchmark. Usage: ./run.sh [runs]   (default 3)
# Needs: Docker, bash, GNU date, python3. Build images first (see README).
set -euo pipefail
cd "$(dirname "$0")"
export MSYS_NO_PATHCONV=1           # Git Bash on Windows: don't rewrite container paths

RUNS=${1:-3}
WARMUP=${WARMUP:-10s}
DURATION=${DURATION:-30s}
CONNS=${CONNS:-64}
RATE=${RATE:-1000}                  # fixed-rate test, requests per second
APP_CPUS=${APP_CPUS:-0-1}           # 2 CPUs, like a small Kubernetes pod
DB_CPUS=${DB_CPUS:-2-4}
LOAD_CPUS=${LOAD_CPUS:-5-7}
APP_MEM=${APP_MEM:-512m}
VARIANTS=${VARIANTS:-"dotnet-jit dotnet-aot rust rust-mimalloc"}
ENDPOINTS="validate claims"

HOSTDIR=$(pwd -W 2>/dev/null || pwd)
RAW=results/raw
mkdir -p "$RAW"

cleanup() { docker rm -f app appnet db >/dev/null 2>&1 || true; }
trap cleanup EXIT
cleanup
docker network inspect bench >/dev/null 2>&1 || docker network create bench >/dev/null

load() { docker run --rm --network bench --cpuset-cpus "$LOAD_CPUS" -v "$HOSTDIR/load:/load:ro" ghcr.io/hatoo/oha "$@"; }
curl_in() { docker run --rm --network bench -v "$HOSTDIR/load:/load:ro" curlimages/curl -s "$@"; }
path_of() { [ "$1" = validate ] && echo /claims/validate || echo /claims; }
mem() { docker exec app sh -c "cat /sys/fs/cgroup/memory/memory.$1 2>/dev/null || cat /sys/fs/cgroup/memory.$2"; }

start_db() {
  docker run -d --name db --network bench --cpuset-cpus "$DB_CPUS" -m 2g bench-pg >/dev/null
  until docker exec db pg_isready -q -h 127.0.0.1 -U bench -d claims; do sleep 0.5; done
}

# Startup = container start -> first HTTP 200 on /health. A holder container owns the network
# namespace (alias "app" on the bench network) and polls 127.0.0.1 in a tight loop, so no Docker
# DNS or network attach time is counted. Both timestamps come from the same (VM) clock.
start_app() {
  docker run -d --name appnet --network bench --network-alias app --cpuset-cpus "$LOAD_CPUS" debian:trixie-slim \
    bash -c 'until exec 3<>/dev/tcp/127.0.0.1/8080 && printf "GET /health HTTP/1.0\r\n\r\n" >&3 && head -1 <&3 | grep -q " 200"; do exec 3<&-; done 2>/dev/null
             date +%s%N > /tmp/ready; sleep infinity' >/dev/null
  docker create --name app --network container:appnet --cpuset-cpus "$APP_CPUS" -m "$APP_MEM" "bench-$1" >/dev/null
  docker start app >/dev/null
  until docker exec appnet test -f /tmp/ready; do sleep 0.2; done
  local started ready
  started=$(date -d "$(docker inspect -f '{{.State.StartedAt}}' app)" +%s%N)
  ready=$(docker exec appnet cat /tmp/ready)
  echo $(( (ready - started) / 1000000 ))
}

smoke() {
  local v=$1
  for ep in validate claims; do
    curl_in -o /dev/null -w "$v $ep valid=%{http_code}\n" -X POST -H 'content-type: application/json' \
      --data-binary @/load/claim.json "http://app:8080$(path_of $ep)"
  done
  curl_in -X POST -H 'content-type: application/json' --data-binary @/load/claim.json http://app:8080/claims/validate \
    > "$RAW/$v-smoke-valid.json"
  curl_in -X POST -H 'content-type: application/json' --data-binary @/load/invalid.json http://app:8080/claims \
    > "$RAW/$v-smoke-invalid.json"
}

stats_sample() {  # one CPU/memory sample of app and db halfway through a load phase
  sleep 15
  docker stats --no-stream --format '{{.Name}},{{.CPUPerc}},{{.MemUsage}}' app db
}

for v in $VARIANTS; do
  docker image inspect -f '{{.Size}}' "bench-$v" > "$RAW/$v-image-bytes.txt"
  for run in $(seq 1 "$RUNS"); do
    echo "== $v run $run"
    start_db
    start_app "$v" > "$RAW/$v-$run-startup-ms.txt"
    echo "   startup $(cat "$RAW/$v-$run-startup-ms.txt") ms"
    sleep 2
    mem usage_in_bytes current > "$RAW/$v-$run-mem-idle.txt"
    [ "$run" = 1 ] && smoke "$v"

    for ep in $ENDPOINTS; do
      url="http://app:8080$(path_of "$ep")"
      args=(--no-tui --output-format json -m POST -T application/json -D /load/claim.json -c "$CONNS")
      load "${args[@]}" -z "$WARMUP" "$url" > /dev/null
      stats_sample > "$RAW/$v-$run-$ep-stats.csv" &
      load "${args[@]}" -z "$DURATION" "$url" > "$RAW/$v-$run-$ep-max.json"
      wait
      load "${args[@]}" -z "$DURATION" -q "$RATE" --latency-correction "$url" > "$RAW/$v-$run-$ep-rate.json"
      echo "   $ep done"
    done

    mem max_usage_in_bytes peak > "$RAW/$v-$run-mem-peak.txt"
    docker exec db psql -qtA -U bench -d claims -c 'select count(*) from claims' > "$RAW/$v-$run-rows.txt"
    docker rm -f app appnet db >/dev/null
  done
done

python3 summarize.py 2>/dev/null || python summarize.py
