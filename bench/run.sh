#!/usr/bin/env bash
# Runs the comparison. Needs Rust. Uses redis-server and PostgreSQL if they are installed,
# and FalkorDB if FALKOR_REDIS and FALKOR_MODULE point at a redis-server and falkordb.so.
# DATA is the directory with the output of `extract`.
set -euo pipefail
cd "$(dirname "$0")"
(cd .. && cargo build --release --quiet)
cargo build --release --quiet
bench=$PWD/target/release/cinderblock-bench
server=$PWD/../target/release/cinderblock
tmp=$(mktemp -d)
pids=()
pg=
stop() {
  [ -z "$pg" ] || $pg "$PGBIN/pg_ctl" -D "$tmp/pg" -m immediate stop >/dev/null 2>&1 || true
  pg=
  [ ${#pids[@]} = 0 ] || kill "${pids[@]}" 2>/dev/null || true
  wait 2>/dev/null || true
  pids=()
  rm -rf "${tmp:?}"/*
}
trap 'stop; rm -rf "$tmp"' EXIT
PGBIN=${PGBIN:-$(ls -d /usr/lib/postgresql/*/bin 2>/dev/null | sort -V | tail -1)}
if [ "$(id -u)" = 0 ]; then as="runuser -u postgres --"; chown postgres "$tmp"; else as=env; fi

# All servers save their changes about every second. FalkorDB does not save any.
for w in ${WORKLOADS:-memory lineage crates clients}; do
  "$server" --dir "$tmp/cinderblock" --listen 127.0.0.1:7601 --sync everysec 2>>"$tmp/log" &
  pids+=($!)
  export CINDERBLOCK=127.0.0.1:7601 CINDERBLOCK_PID=$!
  if command -v redis-server >/dev/null; then
    mkdir "$tmp/redis"
    redis-server --port 7602 --dir "$tmp/redis" --save '' --appendonly yes --appendfsync everysec \
      --busy-reply-threshold 0 >>"$tmp/log" &
    pids+=($!)
    export REDIS=127.0.0.1:7602 REDIS_PID=$!
  fi
  if [ -n "${FALKOR_MODULE:-}" ]; then
    mkdir "$tmp/falkor"
    "$FALKOR_REDIS" --port 7603 --dir "$tmp/falkor" --save '' --loadmodule "$FALKOR_MODULE" >>"$tmp/log" &
    pids+=($!)
    export FALKOR=127.0.0.1:7603 FALKOR_PID=$!
  fi
  if [ -n "$PGBIN" ]; then
    $as "$PGBIN/initdb" -D "$tmp/pg" -U bench -A trust >/dev/null
    $as "$PGBIN/pg_ctl" -D "$tmp/pg" -w -l "$tmp/pg.log" -o "-p 7604 -k $tmp \
      -c listen_addresses=127.0.0.1 -c shared_buffers=1GB -c work_mem=64MB -c max_wal_size=4GB \
      -c synchronous_commit=off -c random_page_cost=1.1 -c jit=off" start >/dev/null
    pg=$as
    export POSTGRES="host=127.0.0.1 port=7604 user=bench dbname=postgres"
  fi
  sleep 1
  "$bench" "$w" "${DATA:-}"
  stop
done
if [ -n "${DATA:-}" ]; then
  "$bench" algorithms "$DATA"
  "$bench" groups "$DATA"
  "$bench" registry "$DATA"
  "$server" --dir "$tmp/cinderblock" --listen 127.0.0.1:7601 --sync everysec 2>>"$tmp/log" &
  pids+=($!)
  sleep 1
  CINDERBLOCK=127.0.0.1:7601 "$bench" pauses "$DATA"
  stop
fi
# Items of the largest graph. 100 million take 7 GB of memory.
for n in ${SCALE:-1000000 10000000}; do
  "$bench" scale "$n"
done
