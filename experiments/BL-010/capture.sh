#!/usr/bin/env bash
# Capture results rather than suppressing negative/inconclusive findings. Public synthetic fixtures only.
set -euo pipefail
mz=$(cd "${1:?pinned Mzizi checkout required}" && pwd)
mkdir -p "${2:?output directory required}"
out=$(cd "$2" && pwd)
mkdir -p "$out/evidence" "$out/results"
cd "$(dirname "$0")"
MZ_PIN=52cc7c07680825d6a1ed1581df87f6eb3053f343
record_failure() { jq -n --arg stage "$1" --arg message "$2" '{execution:"inconclusive",stage:$stage,error:$message}' > "$out/evidence/$1.json"; }
clean_log() { sed -E 's|(/private)?/var/folders/[^ ]+/T/\.tmp[^ /:]+|<synthetic-temp>|g; s|/tmp/\.tmp[^ /:]+|<synthetic-temp>|g' "$1" > "$2"; }
if [ "$(git -C "$mz" rev-parse HEAD)" = "$MZ_PIN" ] && git -C "$mz" diff --quiet HEAD -- . \
  && cargo +1.100.0 build --manifest-path "$mz/Cargo.toml" -p mzizi-lang-compiler --features driver --bin mz-driver > "$out/evidence/mzizi-build.log" 2>&1 \
  && "$mz/target/debug/mz-driver" check admission.mz > "$out/evidence/mzizi-check.log" 2>&1 \
  && "$mz/target/debug/mz-driver" run admission.mz > "$out/evidence/policy.txt" 2> "$out/evidence/mzizi-run.log" \
  && cargo +1.100.0 fmt --check > "$out/evidence/fmt.log" 2>&1 \
  && cargo +1.100.0 clippy --locked --all-targets -- -D warnings > "$out/evidence/clippy.log" 2>&1 \
  && cargo +1.100.0 build --locked > "$out/evidence/build.log" 2>&1; then
  touch "$out/evidence/build-ok"
  if ./target/debug/bl-010 < "$out/evidence/policy.txt" > "$out/replica.raw" 2> "$out/evidence/replica.stderr" && jq -e 'type == "object"' "$out/replica.raw" >/dev/null; then
    clean_log "$out/replica.raw" "$out/evidence/replica.json"
  else
    record_failure replica 'Probe did not emit a complete JSON record; see stderr.'
  fi
  if ./target/debug/gsp_bridge > "$out/gsp.raw" 2> "$out/evidence/gsp.stderr" && jq -e 'type == "object"' "$out/gsp.raw" >/dev/null; then
    clean_log "$out/gsp.raw" "$out/evidence/gsp.json"
  else
    record_failure gsp 'Probe did not emit a complete JSON record; see stderr.'
  fi
else
  record_failure replica 'Pinned compiler, policy, lint or build stage did not complete; see logs.'
  record_failure gsp 'Pinned compiler, policy, lint or build stage did not complete; see logs.'
fi
# Do not release raw transient output, session tokens or environment dumps.
for f in "$out/evidence/"*.log "$out/evidence/"*.stderr; do
  [ -f "$f" ] || continue
  clean_log "$f" "$f.sanitized"; mv "$f.sanitized" "$f"
done
rm -f "$out/replica.raw" "$out/gsp.raw"
rustc +1.100.0 --version > "$out/evidence/toolchain.txt"
lab_sha=$(git rev-parse HEAD)
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
run_id="BL-010-${GITHUB_RUN_ID:-$(date -u +%Y%m%dT%H%M%S)}-${GITHUB_RUN_ATTEMPT:-1}"
sha() { if command -v sha256sum >/dev/null; then sha256sum "$1" | awk '{print $1}'; else shasum -a 256 "$1" | awk '{print $1}'; fi; }
# Preserve failure vs inability to execute. Actual failed assertions are negative;
# startup, transport execution and build blockers without a complete observation are inconclusive.
status=$(jq -nr --slurpfile r "$out/evidence/replica.json" --slurpfile g "$out/evidence/gsp.json" '
  if $r[0].bounded_loop_passed == true and $r[0].two_local_replicas.passed == true and $g[0].passed == true then "positive"
  elif ($r[0].connected == true and ($r[0].cases|length)>0 and $r[0].bounded_loop_passed == false)
       or ($r[0].two_local_replicas.passed == false and $r[0].two_local_replicas.reconnected == true)
       or ($g[0].passed == false and $g[0].three_signed_ntl_nodes_connected == true)
  then "negative" else "inconclusive" end')
if [ ! -f "$out/evidence/build-ok" ]; then status=inconclusive; fi
observed=$(jq -nr --slurpfile r "$out/evidence/replica.json" --slurpfile g "$out/evidence/gsp.json" '"Bounded loop: \($r[0].bounded_loop_passed // false); two local replicas: \($r[0].two_local_replicas.passed // false); real GSP bridge: \($g[0].passed // false). See archived raw records and logs; absent or unexecuted stages are not passes."')
jq -n --arg id "$run_id" --arg now "$now" --arg status "$status" --arg observed "$observed" --arg lab "$lab_sha" --arg os "$(uname -s)" --arg arch "$(uname -m)" --arg toolchain "$(cat "$out/evidence/toolchain.txt")" --arg rsha "$(sha "$out/evidence/replica.json")" --arg gsha "$(sha "$out/evidence/gsp.json")" '{schema_version:"1.0.0",experiment:"BL-010",run_id:$id,title:"Neural memory, reconnect and GSP transport probe",run_at:$now,status:$status,source_revisions:[{repository:"bundu-labs/living-lab",revision:$lab,description:"Experiment source under test"},{repository:"siafuDB/siafudb",revision:"79775a5df1afa345221b9dccead12e6c5a2d4069",description:"Native graph and SyncedDb"},{repository:"siafuDB/cell",revision:"c0e301be9b4623c8e5d0526cc1da210373e10b14",description:"Draft Cell prototype"},{repository:"siafuDB/ntl",revision:"d49a885103008bc5c8cc877635e52833811fe48f",description:"Real signed TCP transport (repository transferred, same commit)"},{repository:"siafuDB/siafudb-gsp",revision:"5455b11f86ddcf27c4bc4b618176a20578b4b726",description:"Actual production-pin GSP wire/relay"},{repository:"mzizi-dev/mzizi",revision:"52cc7c07680825d6a1ed1581df87f6eb3053f343",description:"Compiler and driver from source"}],environment:{os:$os,arch:$arch,toolchain:$toolchain},methodology:"Run the exact pinned compiler and Rust probes against synthetic Cells, actual loopback NTL and GSP relay. Capture gross outcomes and retain diagnostic logs; temporary file system paths are redacted.",expected:"Every bounded admission and durability check, actual socket cut and replay and sealed GSP relay replay/convergence holds.",observed:$observed,evidence:[{kind:"artifact",location:"evidence/replica.json",description:"Bounded signal and actual two-local-replica observations, temporary paths redacted.",sha256:$rsha},{kind:"artifact",location:"evidence/gsp.json",description:"Real GSP over OpenNTL bridge observations.",sha256:$gsha}],limitations:["Synthetic local loopback; not real device/cloud WAN or a reliability estimate.","Application bridge authorization is provisioned out of band; not production GSPN authentication.","The current record Cell prototype is not the target whole-cell envelope.","NTL uses MemoryStore; persistent learning, power loss and multi-writer adversarial convergence are not proved.","Fixed-fixture Mzizi output is not dynamic Rust interop or a competitive held-out benchmark."],synthetic_data_only:true}' > "$out/results/$run_id.json"
