# Microsoft Store 로고 자산 안내

원본 아이콘 `apps/screen-ink/src-tauri/icons/app-icon.png` (1024×1024 RGBA)을 읽기 전용으로 참조하여 `scripts/store-assets.mjs`로 생성한 Microsoft Store Partner Center 등록용 PNG 목록입니다.

## 다시 만들기

```bash
node scripts/store-assets.mjs
```

- ImageMagick(`magick`)과 Node.js가 필요합니다.
- 생성 시 PNG 헤더(IHDR) 해상도와 파일 크기(50 MB 미만)를 자동 검증합니다.

## 1. Partner Center 스토어 목록 업로드용 PNG (이 폴더)

| 파일 | 해상도 | 공식 규격 이름 | 비고 |
|---|---:|---|---|
| `store-tile-300x300.png` | 300×300 px | `1:1 App tile icon` | 앱 제출 시 강력 권장(투명 배경 PNG32, 업로드 시 패키지 아이콘보다 우선 사용) |
| `store-hero-1920x1080.png` | 1920×1080 px | `16:9 Super hero art` | Windows 10/11 앱 권장(텍스트·UI 미포함, 브랜드 다크 `#141416` 바탕 위쪽 2/3 영역에 심볼 배치) |

> Microsoft Learn 공식 문서(`screenshots-and-images`)상 `2:3 Poster art (720×1080 / 1440×2160)`와 `1:1 Box art (1080×1080 / 2160×2160)`는 **게임 전용(This does not apply to apps)**으로 안내되므로 기본 생성에서 제외했습니다. 필요 시 `node scripts/store-assets.mjs --include-optional`로 추가 생성할 수 있습니다.

## 2. MSIX 패키지에 이미 포함된 자산 (중복 생성 안 함)

`docs/store/msix-packaging.md` 및 `apps/screen-ink/src-tauri/packaging/msix/AppxManifest.template.xml`이 아래 기존 파일을 그대로 복사하므로, 이 폴더에 중복 파일을 두지 않습니다.

| 용도 | 파일 위치 | 해상도 |
|---|---|---:|
| 매니페스트 `<Logo>` | `apps/screen-ink/src-tauri/icons/StoreLogo.png` | 50×50 px |
| 앱 목록 아이콘 (`Square44x44Logo`) | `apps/screen-ink/src-tauri/icons/Square44x44Logo.png` | 44×44 px |
| 작은 타일 (`DefaultTile Square71x71Logo`) | `apps/screen-ink/src-tauri/icons/Square71x71Logo.png` | 71×71 px |
| 중간 타일 (`Square150x150Logo`) | `apps/screen-ink/src-tauri/icons/Square150x150Logo.png` | 150×150 px |
| 기타 생성 완료 타일 자산 | `apps/screen-ink/src-tauri/icons/Square{30,89,107,142,284,310}x*.png` | 30~310 px |
