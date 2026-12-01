# 슉쇽 Microsoft Store 고해상도 그래픽 및 문구 띠 틀

- **생성 스크립트**: [`build-art.mjs`](build-art.mjs) (`node docs/store/art/build-art.mjs`)
- **원본 아이콘**: [`docs/brand/official/Shookshok-icon-1024.png`](../../brand/official/Shookshok-icon-1024.png) (원형 조리개 그대로 유지, 가짜 UI/텍스트 미삽입)
- **문구 띠 템플릿**: [`caption-template/`](caption-template/README.md)

## 생성된 Store 그래픽 규격

| 파일 | 해상도 | 크기 | 용도 및 비고 |
|---|---:|---:|---|
| [`store-box-2160x2160.png`](store-box-2160x2160.png) | `2160×2160` px | 983,390 bytes (~0.94 MB) | 1:1 상자 그림 (`Box art` 칸 지원 시 업로드) |
| [`store-poster-1440x2160.png`](store-poster-1440x2160.png) | `1440×2160` px | 708,818 bytes (~0.68 MB) | 2:3 포스터 (`Poster art` 칸 지원 시 업로드 · 9:16 요청 규격의 Store 공식 비율) |
| [`store-hero-3840x2160.png`](store-hero-3840x2160.png) | `3840×2160` px | 1,049,385 bytes (~1.00 MB) | 16:9 슈퍼 히어로 4K (`Super hero art`) |

*(참고: 기존 1:1 앱 타일 300×300 px 자산은 [`docs/store/assets/store-tile-300x300.png`](../assets/store-tile-300x300.png)에 있습니다.)*
