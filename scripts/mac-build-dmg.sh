#!/bin/sh
# 맥 자체 서명 .app·.dmg 빌드(M-sign — 자체 서명 무료 경로)
#
# 사용:  APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/mac-build-dmg.sh
#   신원(인증서)이 없으면 `sh scripts/mac-make-cert.sh`로 키체인에 한 번 만든다.
#
# 하는 일
#   1. 키체인에 그 코드 서명 신원이 있는지 본다(없으면 목록을 보여 주고 멈춤).
#   2. tauri build(app·dmg) — Tauri가 APPLE_SIGNING_IDENTITY로 서명한다.
#   3. 서명 검사 + 지정 요구 사항(DR)을 target/mac-dr.txt에 남기고, 지난번 것과 같은지 알려 준다.
#      DR이 같으면 macOS(TCC)는 같은 앱으로 보고 화면 기록·손쉬운 사용 권한을 이어 준다.
#      임시(ad-hoc) 서명은 DR이 빌드마다 바뀌어(cdhash) 업데이트마다 권한이 풀린다.
set -eu
cd "$(dirname "$0")/.."

verify_elements_bundle() {
  elem_dir="$1/Contents/Resources/elements"
  for f in \
    elements-manifest.json \
    THIRD-PARTY-NOTICES.txt \
    emoji-3d.pak \
    emoji-vec.pak \
    graphics.pak \
    icons.pak \
    illust.pak; do
    if [ ! -f "$elem_dir/$f" ] || [ ! -s "$elem_dir/$f" ]; then
      echo "오류: 요소 리소스가 없거나 크기가 0이에요: $elem_dir/$f" >&2
      return 1
    fi
  done
}

if [ "${1:-}" = "--verify-elements" ]; then
  [ -n "${2:-}" ] || { echo "사용법: sh scripts/mac-build-dmg.sh --verify-elements <.app 경로>" >&2; exit 2; }
  verify_elements_bundle "$2"
  exit $?
fi

# 출시 CI와 같은 Node 메이저(.nvmrc)로 빌드한다 — 프런트 산출물이 Node 판마다 달라지지 않게.
# fnm이 있으면 그 판으로 이 스크립트를 다시 실행하고, 없으면 멈춘다(전역 Node는 건드리지 않는다).
WANT_NODE=$(tr -d ' \r\n' < .nvmrc 2>/dev/null || true)
HAVE_NODE=$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)
if [ -n "$WANT_NODE" ] && [ "$HAVE_NODE" != "${WANT_NODE%%.*}" ]; then
  if [ "${SHOOKSHOK_NODE_REEXEC:-0}" != 1 ] && command -v fnm >/dev/null 2>&1; then
    echo "Node $HAVE_NODE → $WANT_NODE(.nvmrc)로 다시 실행해요"
    SHOOKSHOK_NODE_REEXEC=1 exec fnm exec --using="$WANT_NODE" sh "$0" "$@"
  fi
  echo "Node ${WANT_NODE%%.*}.x가 필요해요(지금 $HAVE_NODE). 설치: fnm install $WANT_NODE"
  exit 2
fi

ID="${APPLE_SIGNING_IDENTITY:-}"
list_identities() { security find-identity -p codesigning | sed -E 's/[0-9A-F]{40}/…/'; }
if [ -z "$ID" ]; then
  echo "APPLE_SIGNING_IDENTITY가 비어 있어요. 키체인의 코드 서명 신원:"
  list_identities
  echo "만드는 법: sh scripts/mac-make-cert.sh"
  exit 2
fi
if ! security find-identity -p codesigning | grep -qF "\"$ID\""; then
  echo "키체인에 코드 서명 신원 '$ID'이 없어요. 있는 것:"
  list_identities
  echo "만들기: sh scripts/mac-make-cert.sh"
  exit 2
fi
# 신뢰를 정하지 않은 인증서도 서명은 된다(받는 맥에서는 어차피 "그래도 열기"). 알려만 준다
if ! security find-identity -v -p codesigning | grep -qF "\"$ID\""; then
  echo "알림: '$ID'은 '항상 신뢰'가 아니에요(서명은 됩니다). 키체인 접근에서 코드 서명을 '항상 신뢰'로 설정할 수 있습니다."
fi
export APPLE_SIGNING_IDENTITY="$ID"

# cargo가 PATH에 없는 셸(앱 안 터미널 등)에서도 되게: rustup(Homebrew)·~/.cargo/bin에서 찾는다
if ! command -v cargo >/dev/null 2>&1; then
  for d in /opt/homebrew/opt/rustup/bin "$HOME/.cargo/bin" /usr/local/opt/rustup/bin; do
    if [ -x "$d/cargo" ]; then PATH="$d:$PATH"; export PATH; break; fi
  done
fi
command -v cargo >/dev/null 2>&1 || { echo "cargo를 찾지 못했어요(rustup 설치 확인: brew install rustup)"; exit 2; }

export TELEMETRY_REQUIRE_CONFIG="${TELEMETRY_REQUIRE_CONFIG:-1}"
export SHOOKSHOK_TELEMETRY_ENV="${SHOOKSHOK_TELEMETRY_ENV:-test}"
export TELEMETRY_ENDPOINT="${TELEMETRY_ENDPOINT:-https://telemetry.ssamuniverse.com/v1/batch}"

npm run app:build -- --bundles app,dmg --features telemetry

VERSION=$(sed -n 's/.*"version": *"\([0-9][0-9.]*\)".*/\1/p' apps/screen-ink/src-tauri/tauri.conf.json | head -1)
APP=$(ls -d target/release/bundle/macos/*.app 2>/dev/null | head -1)
DMG=$(ls -t target/release/bundle/dmg/*"_${VERSION}_"*.dmg 2>/dev/null | head -1 || true)
[ -n "$DMG" ] || DMG=$(ls -t target/release/bundle/dmg/*.dmg 2>/dev/null | head -1 || true)
[ -n "$APP" ] || { echo "빌드한 .app을 찾지 못했어요(target/release/bundle/macos)"; exit 1; }

verify_elements_bundle "$APP"

codesign --verify --deep --strict "$APP"
node scripts/release-verify.mjs --check-telemetry-binary "$APP" --telemetry-endpoint "$TELEMETRY_ENDPOINT" --telemetry-environment "$SHOOKSHOK_TELEMETRY_ENV"
DR=$(codesign -dr - "$APP" 2>&1 | sed -n 's/^designated => //p')
echo "앱: $APP"
[ -n "$DMG" ] && echo "dmg: $DMG"
echo "지정 요구 사항: $DR"

PREV=target/mac-dr.txt
if [ -f "$PREV" ]; then
  if [ "$(cat "$PREV")" = "$DR" ]; then
    echo "지난 빌드와 DR이 같아요 → 덮어 설치해도 권한이 남아야 해요(확인: 설치 뒤 F1이 바로 되는지)"
  else
    echo "오류: 지난 빌드와 DR이 달라졌어요 → 업데이트 시 macOS 권한이 풀립니다. 지난 것: $(cat "$PREV")" >&2
    if [ "${ALLOW_DR_CHANGE:-0}" != "1" ]; then
      echo "의도한 인증서 교체라면 ALLOW_DR_CHANGE=1 을 주고 다시 실행하세요." >&2
      exit 1
    fi
  fi
fi
printf '%s' "$DR" > "$PREV"
