# 슉쇽(ShookShok) 2.0.9 릴리스 노트

- **작성 기준**: `v2.0.8` → `main` (`2.0.9`, 2026-12-11)
- **상태**: Microsoft Store판 전용 보완 판. NSIS·포터블·macOS는 이번에 바뀐 점이 없어 GitHub Releases에 따로 내지 않고 2.0.8을 그대로 둔다(같은 수정은 다음 정기 판에 함께 들어간다).
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.0.8.md](notes-2.0.8.md)

---

## 2. 릴리스 노트 (한국어)

### 바뀐 점 (v2.0.8 → 2.0.9, Microsoft Store판)

- **실행하면 켜졌다고 알려 줌**: 시작 마법사를 이미 마친 상태에서 Store의 '열기'나 시작 메뉴로 슉쇽을 켜면 창이 뜨지 않고, Windows 11은 새 트레이 아이콘을 작업 표시줄 ^ 안에 숨겨서 앱이 켜지지 않은 것처럼 보였습니다. 이제 직접 켰을 때는 "슉쇽이 켜져 있어요" 안내를 잠깐 띄웁니다. 로그인할 때 자동으로 켜질 때와 업데이트 뒤 다시 켜질 때는 지금처럼 조용히 시작합니다. 이미 켜져 있을 때 다시 실행하면 설정 창이 열립니다.

---

## 3. English Release Notes

### What's Changed (v2.0.8 → 2.0.9, Microsoft Store build)

- **Launching now confirms that ShookShok is running**: After setup was finished, opening ShookShok from the Store or the Start menu showed no window, and Windows 11 hides new tray icons under ^ on the taskbar, so the app looked like it did not start. A manual launch now shows a short "ShookShok is running" notice. Launches at sign-in and restarts after an update stay silent, and launching again while it runs opens Settings.
