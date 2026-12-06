#!/usr/bin/env bash
# Usage: bench.sh images
#        bench.sh run <SYSTEM> <SCENARIO> [RUN]
#        bench.sh matrix
# SYSTEM    mine | mine-fixed | mine-none   minipaas (draining | fixed 3 s | none wait)
#           nginx | traefik-hc | traefik
# SCENARIO  s0  no switch (overhead of the proxy itself)
#           s1  one switch v1 -> v2 at second 20
#           s3  s1, but the long requests last 35 s (more than the 30 s drain limit)
#           s6  deploy a broken release at second 20: v1 must keep serving
#           s7  switch v1 <-> v2 every 10 s (DURATION defaults to 300s: 29 switches)
# Env       RATE=500  DURATION=60s  RUNS=10  SYSTEMS="mine nginx traefik"  SCENARIOS=s1

set -euo pipefail
cd "$(dirname "$0")"

# ---- settings (bench/spec.md sections 2-3)
RESULTS=/tmp/bench
CPU_SUT=2 CPU_APP=4-7 CPU_LOAD=8-15 MEM_SUT=2G  # CPU 3, sibling of 2, stays idle
RATE=${RATE:-500}
HOST=app.localhost
REGISTRY=localhost:5000                          # local: deploys get a real digest, no internet
SWITCH_AT=20 EVERY=10                            # s1/s3/s6: switch at second 20; s7: every 10 s
SLOW_EVERY=200 SLOW_MS=5000                      # 1 request in 200 is long: in flight at the switch
APPS=0 CUR_NAME=bench-app-0 CUR= PREV= PID= SWITCH_INFO=null

mkdir -p "$RESULTS"

# Show usage
usage() {
    sed -n '2,/^set -euo/p' bench.sh | grep '^#' | sed 's/^# \{0,1\}//'; exit 1;
}

die() {
    echo "$*" >&2; exit 1;
}

# ready URL [HOST]: 2xx within 60 s, polled every 100 ms like minipaas' own wait_ready
ready() {
    for _ in $(seq 600); do
        curl -sf -o /dev/null --max-time 2 ${2:+-H "Host: $2"} "$1" && return 0
        sleep 0.1
    done
    return 1
}

# run app NAME TAG [docker args]: print http://<container IP>:8080
app() {
    local name=$1 tag=$2
    shift 2
    docker run -d --name "$name" --cpuset-cpus="$CPU_APP" "$@" "testapp:$tag" >/dev/null
    echo "http://$(docker inspect -f '{{.NetworkSettings.Networks.bridge.IPAddress}}' "$name"):8080"
}

cleanup() {
    if [ -n "$PID" ]; then kill "$PID" 2>/dev/null || true; fi
    docker ps -aq --filter 'name=^bench-(app|nginx|traefik)' | xargs -r docker rm -f >/dev/null
    docker ps -aq --filter label=minipaas.host | xargs -r docker rm -f >/dev/null
}

sleep_until() {
    local ms=$((($1 - $(date +%s%N)) / 1000000))
    if [ "$ms" -gt 0 ]; then sleep "$((ms / 1000)).$(printf %03d $((ms % 1000)))"; fi
}

# rss_mb PID: resident memory of every process in PID's cgroup, MB (bench/spec.md section 8)
rss_mb() {
    local cg kb=0 p
    cg=/sys/fs/cgroup$(sed 's/^0:://' "/proc/$1/cgroup") || return 1  # gone: not the root cgroup
    for p in $(cat "$cg/cgroup.procs"); do
        kb=$((kb + $(awk '/^VmRSS/ {s = $2} END {print s + 0}' "/proc/$p/status" 2>/dev/null || echo 0)))
    done
    echo $((kb / 1024))
}

# watch_rss PID OUT: highest rss_mb, sampled every second, kept in OUT
watch_rss() {
    local peak=0 mb
    while mb=$(rss_mb "$1"); do
        if [ "$mb" -gt "$peak" ]; then peak=$mb; echo "$peak" >"$2"; fi
        sleep 1
    done
}

sut_pid() {
    if [ "$SYSTEM" = "${SYSTEM#mine}" ]; then
        docker inspect -f '{{.State.Pid}}' "bench-${SYSTEM%%-*}"
    else
        echo "$PID"
    fi
}

# Mine (minipaas)
mine_up() {
    local drain=${SYSTEM#mine}
    export MINIPAAS_API_KEY MINIPAAS_DB=$RESULTS/mine.db MINIPAAS_REPLICA_CPUS=$CPU_APP
    export MINIPAAS_DRAIN=${drain#-}
    MINIPAAS_API_KEY=$(openssl rand -hex 32)

    rm -f "$MINIPAAS_DB"
    docker start bench-registry >/dev/null 2>&1 \
        || docker run -d --name bench-registry -p 127.0.0.1:5000:5000 registry:2 >/dev/null
    ready http://127.0.0.1:5000/v2/ || die "local registry did not start"
    for tag in v1 v2 broken; do
        docker tag "testapp:$tag" "$REGISTRY/testapp:$tag"
        docker push -q "$REGISTRY/testapp:$tag" >/dev/null
    done
    cargo build --release --quiet --manifest-path ../minipaas/Cargo.toml
    # 1 CPU (core 2) + 2 GB
    systemd-run --user --scope --quiet -p MemoryMax="$MEM_SUT" \
        taskset -c "$CPU_SUT" ../minipaas/target/release/minipaas >"$RESULTS/router.log" 2>&1 &
    PID=$!
    for _ in $(seq 100); do curl -s -o /dev/null http://127.0.0.1:3001/ && break; sleep 0.1; done
    # First deploy
    mine_switch v1 || die "deploy of v1 failed, see $RESULTS/router.log"
    URL=http://127.0.0.1:3000/
}

mine_switch() {
    SWITCH_INFO=$(curl -sf -X POST "http://127.0.0.1:3001/apps/$HOST/deploy?wait=true" \
        -H "Authorization: Bearer $MINIPAAS_API_KEY" -H 'Content-Type: application/json' \
        -d "{\"image\":\"$REGISTRY/testapp:$1\"}")
}

# NGINX UP
nginx_up() {
    local conf=$RESULTS/nginx-conf
    mkdir -p "$conf"
    CUR=$(app bench-app-0 v1)
    cat >"$conf/nginx.conf" <<NGINX
worker_processes 1;  # "auto" starts 16 workers even when pinned to 1 CPU
events {}
http {
    access_log off;
    upstream app { server ${CUR#http://}; keepalive 64; }
    server {
        listen 8090;
        location / {
            proxy_pass http://app;
            proxy_http_version 1.1;  # keep-alive to the upstream, like minipaas' pooled client
            proxy_set_header Connection "";
            proxy_set_header Host \$host;
        }
    }
}
NGINX
    # mount the directory, not the file: sed -i replaces the file. :Z for SELinux
    docker run -d --name bench-nginx --network host --cpuset-cpus="$CPU_SUT" --memory="$MEM_SUT" \
        -v "$conf:/etc/nginx/bench:Z" nginx:1.27 \
        nginx -c /etc/nginx/bench/nginx.conf -g 'daemon off;' >/dev/null
    URL=http://127.0.0.1:8090/
}

nginx_switch() {
    local name=bench-app-$((++APPS)) new
    new=$(app "$name" "$1")
    ready "$new/" || { docker rm -f "$name" >/dev/null; return 1; }
    sed -i "s|server ${CUR#http://};|server ${new#http://};|" "$RESULTS/nginx-conf/nginx.conf"
    docker exec bench-nginx nginx -c /etc/nginx/bench/nginx.conf -s reload >/dev/null 2>&1
    if [ -n "$PREV" ]; then docker rm -f "$PREV" >/dev/null; fi
    PREV=$CUR_NAME CUR_NAME=$name CUR=$new
}

# Traefik
LABELS=(
    --label traefik.enable=true
    --label "traefik.http.routers.app.rule=Host(\`$HOST\`)"
    --label traefik.http.routers.app.entrypoints=web
    --label traefik.http.services.app.loadbalancer.server.port=8080
)
traefik_up() {
    if [ "$SYSTEM" = traefik-hc ]; then
        LABELS+=(
            --label traefik.http.services.app.loadbalancer.healthcheck.path=/
            --label traefik.http.services.app.loadbalancer.healthcheck.interval=200ms
            --label traefik.http.services.app.loadbalancer.healthcheck.timeout=1s
            --label traefik.http.middlewares.retry.retry.attempts=3
            --label traefik.http.routers.app.middlewares=retry
        )
    fi
    docker run -d --name bench-traefik --network host --security-opt label=disable \
        --cpuset-cpus="$CPU_SUT" --memory="$MEM_SUT" \
        -v /var/run/docker.sock:/var/run/docker.sock:ro traefik:v3.6.25 \
        --providers.docker=true --providers.docker.exposedbydefault=false \
        --entrypoints.web.address=:8091 --log.level=ERROR >/dev/null
    app bench-app-0 v1 "${LABELS[@]}" >/dev/null
    URL=http://127.0.0.1:8091/
}

traefik_switch() {
    local name=bench-app-$((++APPS)) new
    new=$(app "$name" "$1" "${LABELS[@]}")  # already in the load balancer from here on
    ready "$new/" || { docker rm -f "$name" >/dev/null; return 1; }
    for _ in $(seq 300); do
        curl -s -H "Host: $HOST" "$URL" | grep -qx "$1" && break
        sleep 0.1
    done
    docker stop -t 10 "$CUR_NAME" >/dev/null  # testapp finishes its requests on SIGTERM, then exits
    CUR_NAME=$name
}

# ---- one run
run_one() {
    SYSTEM=$1 SCENARIO=$2
    local run=${3:-1} dur=${DURATION:-60s} slow=$SLOW_MS plan=() t tag=v2
    case $SYSTEM in mine | mine-fixed | mine-none | nginx | traefik | traefik-hc) ;; *) usage ;; esac
    case $SCENARIO in
        s0) ;;
        s1) plan=("$SWITCH_AT v2") ;;
        s3) plan=("$SWITCH_AT v2") slow=35000 ;;
        s6) plan=("$SWITCH_AT broken") ;;
        s7)
            dur=${DURATION:-300s}
            for ((t = EVERY; t < ${dur%s} - 5; t += EVERY)); do
                plan+=("$t $tag")
                if [ "$tag" = v2 ]; then tag=v1; else tag=v2; fi
            done
            ;;
        *) usage ;;
    esac
    [[ $dur =~ ^[0-9]+s$ && $RATE =~ ^[0-9]+$ && $run =~ ^[0-9]+$ ]] \
        || die "RATE must be a number, DURATION seconds (e.g. 60s), RUN a number"

    local out=$RESULTS/$SYSTEM-$SCENARIO-$run switches= start_ns at ok pid step sut idle watch
    trap cleanup EXIT
    cleanup
    "${SYSTEM%%-*}_up"
    ready "$URL" "$HOST" || die "$SYSTEM did not come up"

    sut=$(sut_pid)
    idle=$(rss_mb "$sut")
    watch_rss "$sut" "$out.rss" &
    watch=$!
    echo "$SYSTEM $SCENARIO run $run: $RATE req/s for $dur, ${#plan[@]} switch(es)"
    start_ns=$(date +%s%N)
    # -timeout 60s: vegeta's default 30 s would fail a 35 s request by itself
    { for _ in $(seq $((SLOW_EVERY - 1))); do echo "GET $URL"; done; echo "GET $URL?delay=$slow"; } |
        /usr/bin/time -f %P -o "$out.cpu" taskset -c "$CPU_LOAD" \
            vegeta attack -rate="$RATE" -duration="$dur" -timeout=60s -header "Host: $HOST" >"$out.bin" &
    pid=$!
    for step in "${plan[@]}"; do
        sleep_until $((start_ns + ${step% *} * 1000000000))
        at=$(date +%s%N) SWITCH_INFO=null
        if "${SYSTEM%%-*}_switch" "${step#* }"; then ok=true; else ok=false; fi
        switches+="${switches:+, }{\"at_ns\": $at, \"to\": \"${step#* }\", \"ok\": $ok, \"info\": ${SWITCH_INFO:-null}}"
    done
    wait "$pid"
    kill "$watch"

    cat >"$out.json" <<JSON
{
  "system": "$SYSTEM", "scenario": "$SCENARIO", "run": $run,
  "rate": $RATE, "duration": "$dur", "url": "$URL", "host": "$HOST", "start_ns": $start_ns,
  "switches": [$switches],
  "rss_mb": {"idle": $idle, "peak": $(cat "$out.rss")},
  "slow": "1 in $SLOW_EVERY, $slow ms",
  "pin": "sut=$CPU_SUT ($MEM_SUT) app=$CPU_APP load=$CPU_LOAD",
  "vegeta_cpu": "$(cat "$out.cpu")",
  "git_commit": "$(git rev-parse --short HEAD)$(git diff --quiet HEAD || echo -dirty)",
  "testapp": {"v1": "$(docker image inspect -f '{{.Id}}' testapp:v1)", "v2": "$(docker image inspect -f '{{.Id}}' testapp:v2)", "broken": "$(docker image inspect -f '{{.Id}}' testapp:broken)"},
  "vegeta": "$(vegeta -version | head -1)"
}
JSON
    jq -e . "$out.json" >/dev/null || die "bad manifest $out.json"
    ./report.py --seconds "$out.bin"
}

case ${1:-} in
    images)
        for tag in v1 v2 broken; do
            docker build -q -t "testapp:$tag" --build-arg VERSION="$tag" ../minipaas >/dev/null
        done
        ;;
    run)
        [ $# -ge 3 ] || usage
        run_one "${@:2}"
        ;;
    matrix)
        rm -f "$RESULTS"/*-*.bin "$RESULTS"/*-*.json "$RESULTS"/*-*.cpu "$RESULTS"/*-*.rss
        for run in $(seq "${RUNS:-10}"); do
            for scenario in ${SCENARIOS:-s1}; do
                for system in ${SYSTEMS:-mine nginx traefik traefik-hc}; do  # interleaved: drift hits all alike
                    echo "== run $run/${RUNS:-10}: $system $scenario"
                    ./bench.sh run "$system" "$scenario" "$run" | tail -2  # summary header + row
                done
            done
        done
        ./report.py --save
        ;;
    *) usage ;;
esac
