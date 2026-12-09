#!/usr/bin/env bash
# Shows the latest CI runs on GitHub and, for a failed one, which jobs and steps failed.
# Public API, no login needed (logs themselves do need one: open the run in the browser).
set -euo pipefail
repo="${1:-area-51-dev/mfaprovider}"
api="https://api.github.com/repos/$repo/actions"

curl -fsS "$api/runs?per_page=5" | node -e '
let s = ""; process.stdin.on("data", d => s += d).on("end", () => {
  for (const r of JSON.parse(s).workflow_runs)
    console.log(r.id, (r.conclusion || r.status).padEnd(12), r.head_sha.slice(0, 7), r.display_title.slice(0, 60));
});'

latest="$(curl -fsS "$api/runs?per_page=1" | node -e '
let s = ""; process.stdin.on("data", d => s += d).on("end", () => console.log(JSON.parse(s).workflow_runs[0].id));')"

echo; echo "Latest run $latest:"
curl -fsS "$api/runs/$latest/jobs" | node -e '
let s = ""; process.stdin.on("data", d => s += d).on("end", () => {
  for (const j of JSON.parse(s).jobs) {
    console.log(" ", (j.conclusion || j.status).padEnd(12), j.name);
    for (const st of j.steps || []) if (st.conclusion === "failure") console.log("      failed step:", st.name);
  }
});'
