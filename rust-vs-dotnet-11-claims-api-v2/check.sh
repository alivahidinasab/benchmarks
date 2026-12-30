#!/usr/bin/env bash
# Is the comparison fair? Every variant must give the same status and the same body for the same claim, and must
# store the same row. Also counts how many network packets one insert sends to the database.
cd "$(dirname "$0")"
source common.sh
mkdir -p results/check
fail=0

for v in $VARIANTS; do
  start_db
  start_app "$v" >/dev/null
  out=results/check/$v.txt
  docker run --rm --network $P -v "$HOSTDIR/load:/load:ro" --entrypoint sh curlimages/curl -c '
    for f in claim invalid emoji-200 emoji-201 no-items; do for p in /claims/validate /claims; do
      echo "== $f $p"
      curl -s -w " [%{http_code}]\n" -X POST -H "content-type: application/json" --data-binary @/load/$f.json http://app:8080$p
    done; done
    echo "== wrong content type"; curl -s -o /dev/null -w "[%{http_code}]\n" -X POST -H "content-type: text/plain" --data-binary @/load/claim.json http://app:8080/claims' > "$out"
  echo "== stored rows" >> "$out"
  docker exec $P-db psql -qtA -U bench -d claims -c "select md5((to_jsonb(c) - 'created_at')::text) from claims c order by id" >> "$out"

  packets() { docker exec $P-db sed -n 's/^ *eth0: *//p' /proc/net/dev | awk '{print $2}'; }
  load "$LOAD_CPUS" -c 1 -n 500 http://app:8080/claims >/dev/null   # connection open, statement prepared
  before=$(packets)
  load "$LOAD_CPUS" -c 1 -n 2000 http://app:8080/claims >/dev/null
  echo "$v: $(awk "BEGIN{printf \"%.1f\", ($(packets) - $before) / 2000}") packets to the database per insert"

  first=${first:-$out}
  diff "$first" "$out" >/dev/null && echo "$v: same answers and rows as $(basename "$first" .txt)" || { echo "$v: DIFFERENT"; diff "$first" "$out" | head -20; fail=1; }
  cleanup
done
exit $fail
