# 슉쇽 Microsoft Store 스크린숏 문구 띠 템플릿

[docs/prd/10-design-system.md](../../../prd/10-design-system.md) 규약(그래파이트 + 다크 아일랜드 `#111214`, 강조 주황 `#FF9F0A`, `IBM Plex Sans KR` + `IBM Plex Mono`)에 맞춰, 실제 Windows 앱 스크린숏에 상단 문구 띠를 깔끔하게 얹는 재사용 템플릿입니다.

## 안전 영역 및 조판 규칙

1. **캔버스 해상도**: `1920×1080` (FHD) 또는 `3840×2160` (4K, 내부 배율 `2×`).
2. **상단 문구 띠 높이**: `1080p` 기준 상단 `168px` (`4K` 기준 `336px`) — Store 카드 하단 1/3 오버레이 영역(`Y = 720~1080`)을 절대 침범하지 않고, 모든 핵심 문구와 피사체를 상단 2/3 안에 둡니다.
3. **색상 토큰**:
   - 다크 아일랜드 바탕: `#111214` (하단 미세 그라데이션 `#16171A`, 경계선 `1px #2C2E35`)
   - 주황 잉크 한 방울(단축키 알약 강조 점/테두리): `#FF9F0A` (텍스트는 `#FFB340`)
   - 주 제목: `#F7F8FA` (`IBM Plex Sans KR`, Bold 700, 44px @1080p)
   - 보조 문구: `#C9CCD3` (`IBM Plex Sans KR`, Regular 400, 22px @1080p)
   - 단축키 알약(섬): `#000000` 알약(`border-radius: 999px`), 테두리 `rgba(255,159,10,0.45)`, `IBM Plex Mono` 600
4. **금지 사항**: 타사 로고·화면, 과장 문구("1위", "최고"), 이모지, 실제 앱 화면을 가리는 중앙 배너.

## 파일 구성

- `template.html`: 브라우저에서 열어 `1~10번` 프리셋(`presets.json` 내장 동기화)과 `ko/en` 언어를 고르고, 실제 촬영한 PNG 스크린숏을 드래그 앤 드롭하면 문구 띠를 합성해 PNG로 즉시 내려받을 수 있는 도구.
- `banner-overlay.svg`: `1920×1080` 기준 순수 SVG 상단 문구 띠 원본(Figma/Inkscape/ImageMagick 합성용).
- `presets.json`: 10장 기획표([screenshot-shotlist.md](../../screenshot-shotlist.md))의 `ko/en` 단축키·큰 문구·보조 문구 데이터.

## 사용 방법

1. `template.html`을 브라우저(Chrome/Edge/Safari)로 엽니다.
2. 상단 컨트롤에서 **장면(01~10)**, **언어(KO/EN)**, **해상도(1920×1080 / 3840×2160)**, **테마(다크 아일랜드 / 라이트 그래파이트)** 를 선택합니다.
3. 실제 Windows에서 촬영한 앱 스크린숏 PNG를 화면에 드래그하거나 **스크린숏 불러오기**로 선택합니다.
4. **PNG 저장**을 누르면 Store 업로드용 합성 PNG(`01-smart-capture.png` 등)가 다운로드됩니다.
