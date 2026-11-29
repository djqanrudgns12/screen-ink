# Code signing policy · 슉쇽 서명 정책 초안

**적용 대상**은 공식 저장소에서 빌드한 Windows 직접 배포용 MSIX입니다. Microsoft Store용 MSIX의 배포 서명은 스토어에서 처리합니다. 맥 CI는 애드혹 서명으로 빌드하고 검증합니다.

| 역할 | 책임 | 공개할 구성원 |
|---|---|---|
| 작성자 | 제품 소스와 빌드·포장 스크립트 유지보수 | 신청 전 저장소 소유자가 확정 |
| 검토자 | 외부 기여자의 변경과 릴리스에 포함할 워크플로 변경 검토 | 신청 전 저장소 소유자가 확정 |
| 릴리스 승인자 | 태그·커밋·빌드 출처와 변경 내용을 확인하고 SignPath에서 매 요청을 수동 승인. 설치 검증 결과를 보고 배포 여부 결정 | 후보 [저장소 소유자](https://github.com/djqanrudgns12). 실제 담당 지정 **[미확인]** |

공식 저장소의 검토된 릴리스 커밋에 대응하는 버전 태그만 서명 요청 대상으로 삼습니다. GitHub 호스팅 러너가 해당 커밋을 빌드하고 포장 검사를 통과한 뒤 직접 배포용 산출물의 ID를 SignPath에 제출합니다. 승인자는 요청의 출처 저장소, 태그와 커밋, 워크플로 실행, 패키지 이름·버전·게시자가 릴리스와 일치하는지 대조합니다. 등록한 승인자가 직접 승인한 결과만 공식 서명판으로 배포합니다.

개인정보 처리와 운영체제 구성 요소의 동작은 프로젝트 개인정보 처리방침에서 안내합니다. [개인정보 처리방침](https://ink.ssamuniverse.com/privacy/)

재단 승인 후 홈페이지와 다운로드 페이지에 넣을 제공자 표기입니다. [재단 정책 원문](https://signpath.org/terms)

> Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).
