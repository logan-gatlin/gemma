set -euo pipefail
repo=logan-gatlin/gemma
branch=refs/heads/machines
for url in "$(git remote get-url origin)" "$(git remote get-url --push origin)"; do
  [[ $url == "https://github.com/$repo.git" ]] || { echo "Unexpected public repository" >&2; exit 1; }
done
tree=$(git rev-parse --verify --end-of-options "$1^{commit}")
git cat-file -e "$tree:.github/workflows/machines.yml"
git fetch origin
base=$(git rev-parse refs/remotes/origin/main)
before=$(git rev-parse --verify -q refs/remotes/origin/machines || true)
export TZ=UTC
GIT_AUTHOR_NAME=$(git log -1 --format=%an "$base")
GIT_AUTHOR_EMAIL=$(git log -1 --format=%ae "$base")
export GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME" GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
snapshot=$(git commit-tree "$tree^{tree}" -p "$base" -m "Check Gemma on Windows and macOS")
check=$(git rev-parse --git-common-dir)/hooks/public-check
result=$("$check" "$snapshot") || { echo "$result" >&2; exit 1; }
[[ $result == fine ]] || { echo "$result" >&2; exit 1; }
echo "Testing $tree as $snapshot"
git push --force-with-lease="$branch:$before" origin "$snapshot:$branch"
for _ in {1..30}; do
  id=$(gh run list -R "$repo" --branch machines --commit "$snapshot" --event push --json databaseId,workflowName --jq '.[] | select(.workflowName=="Machines") | .databaseId')
  [[ -z $id ]] || break
  sleep 3
done
[[ -n $id ]] || { echo "GitHub did not start Machines for $snapshot" >&2; exit 1; }
echo "https://github.com/$repo/actions/runs/$id"
status=0
gh run watch "$id" -R "$repo" --compact --interval 20 --exit-status || status=$?
if ((status)); then
  gh run view "$id" -R "$repo" --json jobs --jq '.jobs[] | select(.conclusion != "success") | [.name, .conclusion, (.steps[] | select(.conclusion == "failure" or .conclusion == "timed_out") | .name)] | join("  ")'
  gh run view "$id" -R "$repo" --log-failed | awk -F '\t' '
    function show() {
      for (i = count > 12 ? count - 12 : 0; i < count; i++) print last[i % 12]
      count = 0
    }
    step != $1 FS $2 { show(); step = $1 FS $2 }
    /test .* \.\.\. FAILED/ { print; next }
    { last[count++ % 12] = substr($0, 1, 320) }
    END { show() }' || echo "GitHub has no complete log for this run" >&2
fi
out=target/elsewhere/$id
gh run download "$id" -R "$repo" -D "$out"
echo "Pictures and reports in $out"
exit "$status"
