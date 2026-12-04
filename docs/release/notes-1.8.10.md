# 슉쇽(ShookShok) 1.8.10 릴리스 노트

- **작성 기준**: `v1.8.9` → `main` (`1.8.10`, 2026-12-04)
- **상태**: Microsoft Store판 전용 보완 판(바탕화면 바로가기를 기본으로). NSIS·포터블·macOS는 바뀐 점이 없어 GitHub Releases에 따로 내지 않고 1.8.9를 그대로 둔다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.9.md](notes-1.8.9.md)

---

## 2. 릴리스 노트 (한국어)

### 바뀐 점 (v1.8.9 → 1.8.10, Microsoft Store판)

- **바탕화면 바로가기를 기본으로**: 시작 마법사를 이미 마친 사용자도 업데이트 뒤 한 번 바탕화면에 슉쇽 아이콘을 만들고, 만든 사실과 끄는 곳을 알려 줍니다(알림의 [지우기]로 바로 지울 수 있음). 마법사 첫 장에서 창을 그냥 닫아도 켜짐이 적용됩니다. 끄거나 직접 지운 아이콘은 다시 만들지 않습니다.

---

## 3. English Release Notes

### What's Changed (v1.8.9 → 1.8.10, Microsoft Store build)

- **Desktop shortcut by default**: Users who already finished setup also get a ShookShok desktop icon once after updating, with a notice that explains it and a Remove button. Closing the first page of the setup wizard also applies the default (on). A shortcut you turn off or delete is never recreated.
