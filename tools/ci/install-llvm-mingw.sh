#!/bin/sh
# Downloads the pinned llvm-mingw release from the official public upstream repo, verifies its SHA-256 against the pin in
# tools/toolchain.env (REQUIRED, fail closed), optionally cross-checks GitHub's recorded asset digest, then extracts it.
# Usage: sh tools/ci/install-llvm-mingw.sh <dest-dir> <info-file>        Needs: curl, python3, tar, xz, sha256sum. NO credentials.
# The upstream repo is public: every request below is unauthenticated. The workflow's GITHUB_TOKEN is scoped to THIS repository
# and is never sent to another repository or host.
set -eu
DEST=${1:?dest dir}; INFO=${2:?info file}
. "$(dirname "$0")/../toolchain.env"
REPO=mstorsjo/llvm-mingw
case "${LLVM_MINGW_SHA256:-}" in
  *[!0-9a-f]*|"") echo "ERROR: LLVM_MINGW_SHA256 in tools/toolchain.env must be a pinned lowercase 64-hex SHA-256 (got '${LLVM_MINGW_SHA256:-}'); refusing to continue." >&2; exit 1 ;;
esac
[ "${#LLVM_MINGW_SHA256}" -eq 64 ] || { echo "ERROR: LLVM_MINGW_SHA256 must be exactly 64 hex characters." >&2; exit 1; }
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT HUP INT TERM

# 1. Public API lookup (unauthenticated, no Authorization header). Used only to confirm the asset exists and to cross-check the digest.
#    Unauthenticated calls are rate-limited (HTTP 403) on shared runners; the pinned hash stays authoritative, so that is a warning only.
API_DIGEST=""; API_STATE=unavailable
if curl -fsSL --retry 2 -H "Accept: application/vnd.github+json" -o "$TMP/release.json" \
     "https://api.github.com/repos/$REPO/releases/tags/$LLVM_MINGW_TAG" 2>"$TMP/api.err"; then
  API_DIGEST=$(python3 - "$LLVM_MINGW_ASSET" "$TMP/release.json" <<'PY'
import json, sys
name, path = sys.argv[1:3]
d = json.load(open(path))
for a in d.get("assets", []):
    if a["name"] == name:
        print((a.get("digest") or "").removeprefix("sha256:")); break
else:
    sys.exit("ERROR: asset %s not in release %s. Available: %s" % (name, d.get("tag_name"), ", ".join(a["name"] for a in d.get("assets", []))))
PY
) || exit 1
  API_STATE=ok
else
  echo "::warning::GitHub API lookup unavailable (likely unauthenticated rate limit): $(tr '\n' ' ' <"$TMP/api.err" | cut -c1-200). Continuing: the pinned SHA-256 is authoritative."
fi

# 2. Download the exact asset name from the official release URL, verify against the pin.
curl -fsSL --retry 3 -o "$TMP/llvm.tar.xz" "https://github.com/$REPO/releases/download/$LLVM_MINGW_TAG/$LLVM_MINGW_ASSET"
ACTUAL=$(sha256sum "$TMP/llvm.tar.xz" | cut -d' ' -f1)
[ "$ACTUAL" = "$LLVM_MINGW_SHA256" ] || { echo "ERROR: archive SHA-256 $ACTUAL != pinned $LLVM_MINGW_SHA256" >&2; exit 1; }
SRC=pinned
if [ -n "$API_DIGEST" ]; then
  [ "$API_DIGEST" = "$ACTUAL" ] || { echo "ERROR: pinned hash matches download but not GitHub's recorded digest $API_DIGEST" >&2; exit 1; }
  SRC="pinned+github-api-digest-crosscheck"
elif [ "$API_STATE" = ok ]; then
  echo "::notice::GitHub API recorded no digest for this asset; verified against the pin only."
fi

# 3. Extract and sanity-check the contents.
mkdir -p "$DEST"; tar -xJf "$TMP/llvm.tar.xz" -C "$DEST" --strip-components=1
for t in clang ld.lld x86_64-w64-mingw32-windres x86_64-w64-mingw32-dlltool; do [ -x "$DEST/bin/$t" ] || { echo "ERROR: $t missing from llvm-mingw archive" >&2; exit 1; }; done
[ -f "$DEST/x86_64-w64-mingw32/bin/libunwind.dll" ] || { echo "ERROR: x86_64 libunwind.dll missing from llvm-mingw archive" >&2; exit 1; }
printf 'llvm_mingw_tag=%s\nllvm_mingw_asset=%s\nllvm_mingw_sha256=%s\nllvm_mingw_sha256_source=%s\n' "$LLVM_MINGW_TAG" "$LLVM_MINGW_ASSET" "$ACTUAL" "$SRC" > "$INFO"
echo "llvm-mingw $LLVM_MINGW_TAG installed: sha256=$ACTUAL ($SRC)"
