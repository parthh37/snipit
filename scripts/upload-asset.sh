#!/bin/bash
# Uploads files to a GitHub release, replacing assets with the same name (from an earlier
# attempt of the same workflow run).
#
#   scripts/upload-asset.sh <release id> <file...>
set -euo pipefail
id=$1
shift
for file in "$@"; do
  name=$(basename "$file")
  gh api --paginate "repos/$GITHUB_REPOSITORY/releases/$id/assets" \
    --jq ".[] | select(.name == \"$name\") | .id" |
    while read -r old; do
      gh api --method DELETE "repos/$GITHUB_REPOSITORY/releases/assets/$old"
    done
  gh api --method POST \
    -H "Content-Type: application/octet-stream" \
    "https://uploads.github.com/repos/$GITHUB_REPOSITORY/releases/$id/assets?name=$name" \
    --input "$file" --jq .browser_download_url
done
