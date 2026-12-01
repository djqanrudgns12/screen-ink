# 새 장면 2차 인식 검증 세트

G3c 인식 일반화 수정 뒤에 새로 수집한 Windows 실제 창 5장면, 100점이다. 287점 회귀 기준선은 `../cases/`에, G3c에서 참고한 1차 96점은 `../holdout/`에 있다. 2차는 규칙과 문턱값을 고정한 상태에서 일반화 성능을 확인하는 판정용이다.

| 사례 | 시험 장면 | 점 |
|---|---|---:|
| `ho2-web` | DISPLAY1 FHD 100% Chrome, 보관소 대시보드 | 25 |
| `ho2-4k` | DISPLAY2 4K 200% Chrome, 같은 대시보드 | 25 |
| `ho2-canvas` | DISPLAY1 FHD 100% Chrome, 2D 막대와 도넛·WebGL 네 구역 | 23 |
| `ho2-occluded` | DISPLAY1 FHD 100%, 왼쪽이 가려진 둥근 지도와 앞 창 컨트롤 | 9 |
| `ho2-win32` | DISPLAY1 FHD 100%, PMv2 Win32 표준 컨트롤 | 18 |

```powershell
cargo run -p ink-platform-fake --bin recog-replay -- --holdout-dir bench/recog/holdout2
cargo run -p ink-platform-fake --bin recog-replay -- --holdout-dir bench/recog/holdout2 --min-top1 80
```

시험 문서는 [pages](../pages)에 있다. 수집 방법, 좌표, 개인정보 확인과 판정은 [Windows 인식 홀드아웃 2차 보고서](../../../docs/benchmark/2026-11-29-holdout2.md)에 기록했다.
