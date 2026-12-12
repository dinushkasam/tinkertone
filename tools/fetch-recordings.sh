#!/usr/bin/env bash
# Downloads the recordings listed in tools/recordings.lock into recordings/
# and checks each file's SHA-256. Files already present and intact are skipped,
# so it is safe to run again. Nothing in recordings/ is committed.
#
# Usage: tools/fetch-recordings.sh [prefix]
# With a prefix, only the paths under recordings/ that start with it are
# fetched, for example `iowa/Flute` for the flute files alone, or `vcsl/` for
# VCSL's piano and drums. The whole lock is about 1.8 GB.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
lock="$root/tools/recordings.lock"
dest="$root/recordings"
prefix="${1:-}"

fetched=0
kept=0
# The path may contain spaces; the URL (percent-encoded) is the last field.
while read -r sha rest; do
  case "$sha" in '' | '#'*) continue ;; esac
  url="${rest##* }"
  path="${rest% *}"
  case "$path" in "$prefix"*) ;; *) continue ;; esac
  file="$dest/$path"
  if [ -f "$file" ] && echo "$sha  $file" | sha256sum --check --status; then
    kept=$((kept + 1))
    continue
  fi
  mkdir -p "$(dirname "$file")"
  echo "Fetching $path"
  curl --fail --location --silent --show-error --output "$file.part" "$url"
  if ! echo "$sha  $file.part" | sha256sum --check --status; then
    rm -f "$file.part"
    echo "Checksum mismatch for $path; the source may have changed." >&2
    exit 1
  fi
  mv "$file.part" "$file"
  fetched=$((fetched + 1))
done <"$lock"

echo "Recordings: $fetched fetched, $kept already present."
