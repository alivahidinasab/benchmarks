#!/usr/bin/env bash
# Runs the whole benchmark: ./run.sh [rounds]   (default 5, about 50 minutes). Build first: ./build.sh
# Every round measures every variant once, and the order rotates, so a slow drift of the machine hits all of them.
cd "$(dirname "$0")"
source common.sh
ROUNDS=${1:-5}
WARMUP=${WARMUP:-15s}                 # the JIT needs load to optimise
DURATION=${DURATION:-20s}
ENDPOINTS=${ENDPOINTS:-validate claims}
RAW=${RAW:-results/raw}
mkdir -p "$RAW"

mem() { docker exec $P-app sh -c "cat /sys/fs/cgroup/memory/memory.$1 2>/dev/null || cat /sys/fs/cgroup/memory.$2"; }
stats_sample() { sleep "$(( ${DURATION%s} / 2 ))"; docker stats --no-stream --format '{{.Name}},{{.CPUPerc}},{{.MemUsage}}' $P-app $P-db $P-load; }

read -ra list <<< "$VARIANTS"
for v in "${list[@]}"; do docker image inspect -f '{{.Size}}' "$P-$v" > "$RAW/$v-image-bytes.txt"; done

for round in $(seq 1 "$ROUNDS"); do
  for i in "${!list[@]}"; do
    v=${list[$(( (i + round - 1) % ${#list[@]} ))]}
    f=$RAW/$v-$round
    start_db
    start_app "$v" > "$f-startup-ms.txt"
    sleep 1
    mem usage_in_bytes current > "$f-mem-idle.txt"
    for ep in $ENDPOINTS; do
      url=http://app:8080$(path_of $ep)
      load "$LOAD_CPUS" -c "$CONNS" -z "$WARMUP" "$url" >/dev/null
      stats_sample > "$f-$ep-stats.csv" &
      load "$LOAD_CPUS" -c "$CONNS" -z "$DURATION" "$url" > "$f-$ep-max.json"
      wait
      load "$LOAD_CPUS" -c "$CONNS" -z "$DURATION" -q "$RATE" --latency-correction "$url" > "$f-$ep-rate.json"
    done
    mem max_usage_in_bytes peak > "$f-mem-peak.txt"
    cleanup
    echo "$(date +%T) round $round $v: startup $(cat "$f-startup-ms.txt") ms," \
      $(for ep in $ENDPOINTS; do grep -o '"requestsPerSec": *[0-9]*' "$f-$ep-max.json" | sed "s/.*: */$ep /"; done)
  done
done

PY=$(command -v python3 || command -v python); "$PY" summarize.py "$RAW"
