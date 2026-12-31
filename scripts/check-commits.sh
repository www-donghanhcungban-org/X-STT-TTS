#!/usr/bin/env bash
# Commit subjects between BASE and HEAD, and the pull request's TITLE, follow Conventional Commits.
# A new crate needs its line in the pull request's BODY.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${BASE:?}" "${HEAD:?}" "${TITLE:?}"

pattern='^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test)(\([^)]+\))?!?: .+|^Revert ".+'
wrong=0
check() {
  if ! [[ $1 =~ $pattern ]] || [ "${#1}" -gt 100 ]; then
    echo "Not a conventional subject of at most 100 characters: $1" >&2
    wrong=1
  fi
}
check "$TITLE"
while IFS= read -r subject; do
  check "$subject"
done < <(git log --no-merges --format=%s "$BASE..$HEAD")

names() { git show "$1:Cargo.lock" | sed -n 's/^name = "\(.*\)"$/\1/p' | sort -u; }
added=$(comm -13 <(names "$(git merge-base "$BASE" "$HEAD")") <(names "$HEAD"))
if [ -n "$added" ]; then
  # The template's line, ticked and naming the crates.
  line=$(grep -iE '^- \[x\] Phụ thuộc mới:' <<<"${BODY:-}" || true)
  value="${line#*:}"
  if ! [[ $value =~ [a-zA-Z] ]] || [[ $value =~ ^[[:space:]]*[Kk]hông ]] || [[ $value == *'(không có thì ghi'* ]]; then
    printf 'New crates need the line "Phụ thuộc mới" in the description:\n%s\n' "$added" >&2
    wrong=1
  fi
fi
exit "$wrong"
