#!/usr/bin/env bash
# Put one commit live on Vercel.
#
# Merges to main are built by Vercel but not put on the live domains. A minor
# or major release calls this with the released commit: it finds the build
# Vercel already made for that commit and points the live domains at it. Nothing
# is built twice; a commit that has no build (or whose build was skipped) is
# built once here.
#
# Needs: VERCEL_TOKEN, VERCEL_TEAM_ID, VERCEL_PROJECTS (names, space separated),
# REPO (owner/name) and SHA. Optional: BRANCH (default main), WAIT_MINUTES.
set -euo pipefail

: "${VERCEL_TOKEN:?The VERCEL_TOKEN secret is not set, so nothing can go live from here.}"
: "${VERCEL_TEAM_ID:?}" "${VERCEL_PROJECTS:?}" "${REPO:?}" "${SHA:?}"
BRANCH="${BRANCH:-main}"
WAIT_MINUTES="${WAIT_MINUTES:-30}"

api() { # METHOD PATH [JSON]
  local sep='?'
  [[ "$2" == *\?* ]] && sep='&'
  local out
  if ! out="$(curl -sS --fail-with-body --max-time 60 -X "$1" \
    -H "Authorization: Bearer ${VERCEL_TOKEN}" \
    -H 'Content-Type: application/json' \
    ${3:+--data "$3"} \
    "https://api.vercel.com$2${sep}teamId=${VERCEL_TEAM_ID}")"; then
    echo "::error::Vercel refused $1 ${2%%\?*}: ${out:0:300}" >&2
    return 1
  fi
  printf '%s' "$out"
}

# "<id> <state>" of the newest production build of the commit, or nothing.
find_build() {
  api GET "/v6/deployments?projectId=$1&target=production&sha=${SHA}&limit=1" |
    jq -r '.deployments[0] // empty | "\(.uid) \(.readyState // .state)"'
}

start_build() {
  api POST '/v13/deployments?forceNew=1' "$(jq -n \
    --arg name "$1" --arg org "${REPO%%/*}" --arg repo "${REPO##*/}" \
    --arg ref "$BRANCH" --arg sha "$SHA" \
    '{name: $name, project: $name, target: "production",
      gitSource: {type: "github", org: $org, repo: $repo, ref: $ref, sha: $sha}}')" |
    jq -r '.id'
}

go_live() {
  local project="$1" build='' id='' state='' started='' deadline
  deadline=$((SECONDS + WAIT_MINUTES * 60))
  while :; do
    build="$(find_build "$project")" || return 1
    id="${build%% *}" state="${build##* }"
    case "$state" in
      READY) break ;;
      ERROR)
        echo "::error::${project}: the Vercel build of ${SHA} failed, so the live site was left as it is."
        return 1
        ;;
      '' | CANCELED)
        if [ -z "$started" ]; then
          started="$(start_build "$project")" || return 1
          echo "${project}: no finished build of ${SHA}, started ${started}."
        fi
        ;;
    esac
    if ((SECONDS > deadline)); then
      echo "::error::${project}: no build of ${SHA} was ready after ${WAIT_MINUTES} minutes (last state: ${state:-none}). The live site was left as it is."
      return 1
    fi
    sleep 15
  done
  # The same tag can arrive twice (by hand and from a run); once is enough.
  if [ "$(api GET "/v9/projects/${project}" | jq -r '.targets.production.id // empty')" = "$id" ]; then
    echo "${project}: ${id} is already live."
    return 0
  fi
  api POST "/v10/projects/${project}/promote/${id}" '{}' >/dev/null || return 1
  echo "${project}: ${id} is going live." | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
}

failed=0
for project in $VERCEL_PROJECTS; do
  go_live "$project" || failed=1
done
exit "$failed"
