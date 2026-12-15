#!/usr/bin/env bash
# 맥·Linux(또는 Windows)에서 Windows 타깃 크레이트를 링크 없이 clippy로 검사한다.
# 준비(macOS): rustup, clippy, Homebrew의 llvm (+ 선택: cargo-xwin 시 libwebp-sys 포함 전체 검사)
# 준비(Linux): rustup, clippy, clang·llvm·lld (+ 선택: cargo-xwin)
set -euo pipefail
cd "$(dirname "$0")/.."

if command -v brew >/dev/null; then
  prefix=$(brew --prefix)
  export PATH="$prefix/opt/rustup/bin:$prefix/opt/llvm/bin:$PATH"
fi
export PATH="$PATH:$HOME/.cargo/bin:$HOME/.local/bin"
target=x86_64-pc-windows-msvc

is_windows_host=0
case "$(uname -s)" in
  MINGW*|CYGWIN*|MSYS*|Windows_NT*) is_windows_host=1 ;;
esac

# Windows 호스트는 MSVC(cl.exe·rc.exe)로 그대로 검사한다 — LLVM 도구를 요구하거나 C 컴파일러를 바꾸지 않는다.
# 교차 검사(맥·Linux): Tauri 빌드 스크립트는 cargo check에서도 앱 아이콘·버전 리소스를 llvm-rc로 컴파일하고,
# C 의존(libwebp-sys 등)은 clang-cl로 컴파일한다. 둘 다 미리 확인한다(scripts/doctor.mjs의 판정과 같은 조건).
if [[ "$is_windows_host" -eq 0 ]]; then
  export CC_x86_64_pc_windows_msvc="${CC_x86_64_pc_windows_msvc:-clang-cl}"
  missing=()
  command -v llvm-rc >/dev/null || missing+=(llvm-rc)
  command -v "$CC_x86_64_pc_windows_msvc" >/dev/null || missing+=("$CC_x86_64_pc_windows_msvc")
  if [[ ${#missing[@]} -gt 0 ]]; then
    case "$(uname -s)" in
      Darwin*)
        echo "${missing[*]}이(가) 필요합니다. brew install llvm으로 설치하세요." >&2
        ;;
      Linux*)
        echo "${missing[*]}이(가) 필요합니다. sudo apt install -y clang llvm lld (또는 sudo dnf install -y clang llvm lld)로 설치하세요." >&2
        ;;
      *)
        echo "${missing[*]}이(가) 필요합니다. LLVM(llvm-rc, clang-cl)을 설치해 PATH에 추가하세요." >&2
        ;;
    esac
    exit 1
  fi
fi
rustup target add "$target"

if [[ "$is_windows_host" -eq 1 ]] || command -v cargo-xwin >/dev/null; then
  runner=(cargo)
  if [[ "$is_windows_host" -eq 0 ]] && command -v cargo-xwin >/dev/null; then
    runner=(cargo xwin)
    # libwebp-sys는 _MSC_VER를 보고 SSE4.1 경로를 켜는데, 실제 MSVC와 달리 clang-cl은 그 명령을
    # 대상 기능 없이 쓰지 못하게 막는다. cargo-xwin이 CC·CFLAGS_<대상>을 덮어쓰므로 clang-cl이
    # 직접 읽는 CL(앞에 붙는 옵션)로 켠다. 대상도 함께 줘야 대상 없이 도는 컴파일러 판별(기본 arm64)이
    # 이 옵션을 거부하지 않는다 — 교차 검사에서만 쓰고 산출물은 배포하지 않는다.
    export CL="${CL:+$CL }--target=$target /clang:-msse4.1"
  fi
  "${runner[@]}" clippy --locked --workspace --exclude ink-platform-macos --target "$target" --all-targets -- -D warnings
  "${runner[@]}" clippy --locked -p ink-platform-windows -p tauri-plugin-screen-ink --target "$target" --features exe-updater,telemetry --all-targets -- -D warnings
  "${runner[@]}" clippy --locked -p ink-platform-windows -p tauri-plugin-screen-ink --target "$target" --features store-build,telemetry --all-targets -- -D warnings
  "${runner[@]}" clippy --locked -p tauri-plugin-screen-ink --target "$target" --features exe-updater,telemetry,admin-stats --all-targets -- -D warnings
  "${runner[@]}" clippy --locked -p tauri-plugin-screen-ink --target "$target" --features store-build,telemetry,admin-stats --all-targets -- -D warnings
  "${runner[@]}" clippy --locked -p tauri-plugin-screen-ink --target "$target" --features exe-updater,require-authenticode,telemetry --all-targets -- -D warnings
else
  # 호스트에 Windows UCRT/MSVC 헤더(xwin)가 없으면 C stdlib(libwebp-sys) 미포함 순수 Rust 크레이트만 검사한다.
  pure_pkgs=(-p ink-platform-windows -p ink-app -p ink-domain -p ink-vision -p ink-store -p ink-platform-fake)
  cargo clippy --locked "${pure_pkgs[@]}" --target "$target" --all-targets -- -D warnings
  cargo clippy --locked -p ink-platform-windows --target "$target" --features exe-updater --all-targets -- -D warnings
  cargo clippy --locked -p ink-platform-windows --target "$target" --features store-build --all-targets -- -D warnings
  echo "참고: libwebp-sys C 헤더(cargo-xwin)가 없어 tauri-plugin-screen-ink·screen-ink Windows 타깃은 Windows CI에서 검증됩니다."
fi
