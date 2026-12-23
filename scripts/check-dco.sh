#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Checks that every commit in BASE..HEAD has a Signed-off-by line matching
# its author (Developer Certificate of Origin). Merge commits are skipped.
set -euo pipefail
base="${1:?usage: check-dco.sh BASE HEAD}"
head="${2:?usage: check-dco.sh BASE HEAD}"
failed=0
for sha in $(git rev-list --no-merges "$base..$head"); do
  author="$(git show -s --format='%an <%ae>' "$sha")"
  if ! git show -s --format='%B' "$sha" | grep -qiF "Signed-off-by: $author"; then
    echo "::error::Commit $sha ($(git show -s --format=%s "$sha")) has no 'Signed-off-by: $author'."
    failed=1
  fi
done
if [ "$failed" -ne 0 ]; then
  echo "Add a sign-off with: git commit --amend -s   (or git rebase --signoff $base)"
  exit 1
fi
echo "All commits are signed off."
