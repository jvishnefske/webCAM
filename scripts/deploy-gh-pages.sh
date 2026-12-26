#!/usr/bin/env bash
# Publish a built site into the root of a gh-pages checkout and push it.
#
# usage: scripts/deploy-gh-pages.sh <dist-dir> <pages-checkout> <commit-message>
#
# The branch root also holds content this script does not own: PR previews
# under pr-preview/ and hand-maintained sub-apps (dag/, animal-survival/).
# So instead of wiping the root, each run records the files it published in
# .deploy-manifest and, on the next run, removes only the files that the
# previous run published and the new build no longer contains (old hashed
# Trunk bundles). Files never listed in a manifest are left alone.
set -euo pipefail

manifest=.deploy-manifest

die() {
  echo "deploy-gh-pages: $*" >&2
  exit 1
}

[[ $# -eq 3 ]] || die "usage: $0 <dist-dir> <pages-checkout> <commit-message>"
dist=$1
site=$2
message=$3

[[ -d $dist ]] || die "no such dist directory: $dist"
[[ -d $site/.git ]] || die "not a git checkout: $site"
dist=$(cd "$dist" && pwd)
site=$(cd "$site" && pwd)
[[ -f $dist/index.html ]] || die "$dist has no index.html; refusing to publish"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Every file of the new build, relative to the dist root.
(cd "$dist" && find . -type f ! -path "./$manifest" -printf '%P\n') | LC_ALL=C sort > "$work/new"
if grep -q -E '^(pr-preview|\.git)(/|$)' "$work/new"; then
  die "build output collides with pr-preview/ or .git; refusing to publish"
fi

cd "$site"
if [[ -f $manifest ]]; then
  LC_ALL=C sort -u "$manifest" > "$work/old"
  LC_ALL=C comm -23 "$work/old" "$work/new" > "$work/stale"
  while IFS= read -r path; do
    case $path in
      '' | /* | .. | ../* | */.. | */../* | .git | .git/* | pr-preview | pr-preview/*)
        echo "deploy-gh-pages: ignoring unsafe manifest entry '$path'" >&2
        ;;
      *)
        git rm -q --ignore-unmatch -- "$path"
        ;;
    esac
  done < "$work/stale"
fi

cp -R "$dist/." .
cp "$work/new" "$manifest"
touch .nojekyll

git add -A .
if git diff --cached --quiet; then
  echo "deploy-gh-pages: nothing changed"
  exit 0
fi
git commit -q -m "$message"

branch=$(git rev-parse --abbrev-ref HEAD)
for attempt in 1 2 3; do
  if git push -q origin "HEAD:$branch"; then
    echo "deploy-gh-pages: published $(git rev-parse --short HEAD) to $branch"
    exit 0
  fi
  echo "deploy-gh-pages: push attempt $attempt rejected; rebasing on $branch" >&2
  git pull -q --rebase origin "$branch"
done
die "could not push to $branch after 3 attempts"
