#!/bin/sh
# 맥 릴리스 초안 만들기(R2-UPD-5): 서명 빌드 → .app.zip + SHA-256 → latest-mac.json → GitHub 릴리스 **초안**.
# 게시(초안 → 공개)는 사람이 GitHub에서 확인한 뒤 한다 — 공개하는 순간 모든 사용자의 앱이 하루 안에 받는다.
#
# 사용:  APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh "노트1" "노트2" "노트3" "노트4" "노트5"
#   판 번호는 apps/screen-ink/src-tauri/tauri.conf.json의 version을 먼저 올려 둔다(앱이 이 번호와 목록을 견준다).
#   notes는 구버전 맥 앱 호환을 위해 문자열 배열(string[], 최대 5줄)을 유지한다.
#
# 받는 쪽(앱)은 ink-platform-macos/src/updater.rs:
#   https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json 을 받아
#   url의 zip을 받고 sha256 확인 → 풀고 → 지금 앱과 같은 인증서 서명인지 codesign으로 확인 → 바꿔 끼우고 다시 연다.
set -eu
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/.*"version": *"\([0-9][0-9.]*\)".*/\1/p' apps/screen-ink/src-tauri/tauri.conf.json | head -1)
[ -n "$VERSION" ] || { echo "tauri.conf.json에서 판 번호를 못 읽었어요"; exit 1; }
TAG="v$VERSION"
REPO="djqanrudgns12/screen-ink"

SHOOKSHOK_TELEMETRY_ENV=production sh scripts/mac-build-dmg.sh

APP=$(ls -d target/release/bundle/macos/*.app 2>/dev/null | head -1)
DMG=$(ls -t target/release/bundle/dmg/*"_${VERSION}_"*.dmg 2>/dev/null | head -1 || true)
[ -n "$APP" ] || { echo "빌드한 .app을 찾지 못했어요"; exit 1; }
[ -n "$DMG" ] || { echo "현재 판(${VERSION})의 .dmg를 찾지 못했어요(target/release/bundle/dmg)"; exit 1; }
OUT=target/release/upload
rm -rf "$OUT"; mkdir -p "$OUT"
ZIP="$OUT/Shookshok_${VERSION}_aarch64.app.zip"
/usr/bin/ditto -c -k --keepParent "$APP" "$ZIP"
SHA=$(/usr/bin/shasum -a 256 "$ZIP" | awk '{print $1}')
SIZE=$(/usr/bin/stat -f %z "$ZIP")
RELEASE_DATE=$(/bin/date -u +%Y-%m-%d)
cp "$DMG" "$OUT/"

# 바뀐 점(인자 최대 5개; 미전달 시 notes-<v>.md §1에서 자동 추출) → JSON 배열 (v0.4.0 Vec<String> 하위 호환, `!` 미포함)
NOTES_FILE="docs/release/notes-${VERSION}.md"
NOTE_ITEMS="[]"
NOTE_ITEMS_EN="[]"
TOTAL_CHANGES_LINE=""
if [ "$#" -gt 0 ]; then
  NOTES=$(node -e 'console.log(JSON.stringify(process.argv.slice(1, 6).map((s) => String(s).replace(/^\[!\]\s*|^!\s*/, ""))))' "$@")
  NOTES_BODY=$(printf '%s\n' "$@")
elif [ -f "$NOTES_FILE" ]; then
  FEED_META=$(node --input-type=module -e '
    import fs from "node:fs";
    import { extractNotesFromMarkdown } from "./scripts/sign-release-feeds.mjs";
    const parsed = extractNotesFromMarkdown(fs.readFileSync(process.argv[1], "utf8"));
    console.log(JSON.stringify({
      notes: parsed.macNotes.slice(0, 5),
      noteItems: parsed.noteItems.slice(0, 5),
      noteItemsEn: parsed.noteItemsEn.slice(0, 5),
      totalChanges: parsed.totalChanges,
      body: parsed.macNotes.slice(0, 5).join("\n"),
    }));
  ' "$NOTES_FILE")
  NOTES=$(printf '%s' "$FEED_META" | node -e 'const d = JSON.parse(require("fs").readFileSync(0, "utf8")); console.log(JSON.stringify(d.notes));')
  NOTE_ITEMS=$(printf '%s' "$FEED_META" | node -e 'const d = JSON.parse(require("fs").readFileSync(0, "utf8")); console.log(JSON.stringify(d.noteItems));')
  NOTE_ITEMS_EN=$(printf '%s' "$FEED_META" | node -e 'const d = JSON.parse(require("fs").readFileSync(0, "utf8")); console.log(JSON.stringify(d.noteItemsEn));')
  TOTAL_CHANGES=$(printf '%s' "$FEED_META" | node -e 'const d = JSON.parse(require("fs").readFileSync(0, "utf8")); console.log(d.totalChanges || 0);')
  NOTES_BODY=$(printf '%s' "$FEED_META" | node -e 'const d = JSON.parse(require("fs").readFileSync(0, "utf8")); console.log(d.body);')
  if [ "$TOTAL_CHANGES" -gt 0 ]; then
    TOTAL_CHANGES_LINE="  \"total_changes\": $TOTAL_CHANGES,"
  fi
else
  NOTES="[]"
  NOTES_BODY=""
fi
cat > "$OUT/latest-mac.json" <<EOF
{
  "version": "$VERSION",
  "releaseDate": "$RELEASE_DATE",
  "sizeBytes": $SIZE,
  "releaseUrl": "https://github.com/$REPO/releases/tag/$TAG",
  "notes": $NOTES,
  "note_items": $NOTE_ITEMS,
  "note_items_en": $NOTE_ITEMS_EN,
${TOTAL_CHANGES_LINE}
  "url": "https://github.com/$REPO/releases/download/$TAG/$(basename "$ZIP")",
  "sha256": "$SHA"
}
EOF

echo "올릴 파일:"; ls -la "$OUT"
if command -v gh >/dev/null 2>&1 && gh release view "$TAG" --repo "$REPO" --json isDraft >/dev/null 2>&1; then
  # Windows 태그 빌드(release-msix.yml attach-draft)가 먼저 만든 초안에 합류한다. 공개된 릴리스에는 올리지 않는다.
  [ "$(gh release view "$TAG" --repo "$REPO" --json isDraft --jq .isDraft)" = "true" ] || { echo "$TAG 은 이미 공개됐어요 — 맥 파일을 올리지 않습니다."; exit 1; }
  gh release upload "$TAG" --repo "$REPO" --clobber "$OUT"/*
  echo "기존 초안 $TAG 에 맥 파일을 올렸어요 → release:verify --draft $TAG --require-mac 뒤 게시하세요."
elif command -v gh >/dev/null 2>&1; then
  gh release create "$TAG" --repo "$REPO" --draft --title "슉쇽 $VERSION" --notes "$NOTES_BODY" "$OUT"/*
  echo "초안을 만들었어요 → GitHub에서 확인 뒤 [Publish release]를 누르면 앱들이 하루 안에 받아요."
else
  echo "gh가 없어요 — $OUT 의 파일을 릴리스 $TAG 에 직접 올리고 게시하세요."
fi
