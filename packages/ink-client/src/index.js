// InkClient — UI(ink-ui)가 앱 핵심과 이야기하는 유일한 문(PRD R-ARCH-1, 03 §1).
// 단독 앱과 Tidy 플러그인, 브라우저 미리보기(Fake)가 같은 모양을 지킨다.

/**
 * @typedef {'windows'|'macos'} Platform
 * @typedef {'system'|'light'|'dark'} ThemePref
 * @typedef {'global'|'capture'|'draw'|'zoom'} ShortcutScope
 * @typedef {'ok'|'warn'|'conflict'|'off'} ShortcutStatus
 *
 * @typedef {Object} ShortcutRow
 * @property {string} id            확정본 칸 id(예: 'region', 'd-pen')
 * @property {ShortcutScope} scope
 * @property {string} label         화면에 쓰는 이름(12자 안)
 * @property {string} group         묶음 id: 'capture' | 'tools' | 'quick' | 'capture-mode' | 'draw-mode' | 'zoom-mode'
 * @property {string} combo         지금 값('F1', 'Alt+Shift+D', 빈 문자열 = 비움)
 * @property {ShortcutStatus} status
 * @property {string} [reason]      막힘·주의·겹침 이유 한 줄
 * @property {string} [owner]       겹친 앱 이름(Snipaste 등)
 * @property {boolean} [later]      후속 기능(딱지 "후속")
 * @property {boolean} [windowsOnly]
 *
 * @typedef {Object} ConflictSummary
 * @property {number} count
 * @property {string} [app]         원인이 대체 앱 하나면 그 이름 → "끄는 법" 먼저
 * @property {string[]} combos
 *
 * @typedef {'standardConfirmed'|'macMediaDefault'|'macThirdPartyUnverified'|'unknown'} FKeyStatus
 * @typedef {'apple'|'logitech'|'keychron'|'other'} KeyboardVendor
 *
 * @typedef {Object} KeyboardState
 * @property {FKeyStatus} fkeyStatus
 * @property {boolean} [macFnState]
 * @property {boolean} hasApple
 * @property {boolean} hasThirdParty
 * @property {KeyboardVendor} [vendorHint]
 * @property {boolean} logiOptionsRunning
 * @property {boolean} logiOptionsInstalled
 * @property {boolean} karabinerRunning
 * @property {boolean} verified
 * @property {string} fingerprint
 *
 * @typedef {Object} InkState
 * @property {Platform} platform
 * @property {ThemePref} theme
 * @property {boolean} hotkeysEnabled
 * @property {number} pinnedCount   창 항상 위 고정(R-TOP) 개수
 * @property {number} [pins]        캡처 핀(R-CAP-29) 개수
 * @property {number} [hiddenPins]  숨겨져 있는 핀 개수
 * @property {{id: number, capturedAt: number, thumbUrl: string}[]} [recentCaptures]   최근 찍은 순서, 찍은 시각은 유닉스 초
 * @property {RecordingState} recording   녹화(05 §8) — active면 트레이 빨간 점·녹화 섬·빨간 꺾쇠 창
 * @property {Record<string, any>} settings   설정 값(05 §1 표의 키)
 * @property {number} [settingsRevision]      다중 창 설정 동기화용 단조 증가 개정 번호
 * @property {ShortcutRow[]} shortcuts
 * @property {ConflictSummary} conflicts
 * @property {string} version
 * @property {boolean} readonly      더 새 버전 설정·쓸 수 없는 폴더 → 바꿔도 저장 안 함(안내 띠)
 * @property {{path: string, portable: boolean, readOnly: boolean}} location  설정 파일 위치(S05 데이터 > 설정 위치)
 * @property {string} [defaultOutputFolder]  output.folder가 비어 있을 때 사용하는 실제 기본 저장 폴더 경로
 * @property {number} [historyCount]         settings.json에 현재 보관 중인 캡처 영역 기록 개수
 * @property {'unpackaged'|'msix-store'|'msix-direct'} [channel]  설치 채널(MSIX 패키지/설치/포터블 구분)
 * @property {string} [autostartNotice]  MSIX StartupTask 차단(DisabledByUser·정책) 시 설정 화면 한 줄 안내
 * @property {boolean} [desktopShortcut]  MSIX판 바탕화면 바로가기 유무(앱이 만든다). 비패키지·맥은 없음 → 스위치 숨김
 * @property {boolean} [desktopShortcutOffer]  새 설치 마법사 첫 장에서 바로가기를 기본 켜짐으로 제안 중(첫 장을 떠날 때 적용)
 * @property {string[]} notices      시작할 때 한 번 알려 줄 문구(손상 복구 등)
 * @property {Mode} [mode]          지금 모드(오버레이 창이 캡처·판서 화면을 고른다)
 * @property {Permissions} [permissions]  맥 화면 기록·손쉬운 사용 권한(M10). Windows는 없음
 * @property {'granted'|'notDetermined'|'denied'|'unsupported'} [microphone]
 * @property {KeyboardState} [keyboard]  키보드·기능 키(F1~F12) 동작 상태 및 제조사 힌트
 * @property {WindowKeyNotice | null} [windowKeyNotice]  Windows F2→Ctrl+F1 1회 전환 배너 표시 상태
 * @property {DefaultsNotice | null} [defaultsNotice]  기존 사용자에게 기본 단축키 2판(Ctrl+1~4 · Alt+1~4)으로 바꿀지 1회 묻는 배너 상태
 *
 * @typedef {Object} DefaultsNotice
 * @property {{ id: string, currentCombo: string, recommendedCombo: string }[]} changes  아직 옛 기본값을 쓰는 칸만(직접 바꾼 칸 제외)
 *
 * @typedef {Object} WindowKeyNotice
 * @property {string} currentCombo
 * @property {string} recommendedCombo
 * @property {boolean} conflictBlocked
 *
 * @typedef {Object} Permissions
 * @property {boolean} screen          화면 기록(켠 뒤에는 다시 시작해야 true)
 * @property {boolean} accessibility   손쉬운 사용(켜면 바로 true)
 * @property {boolean} screenRevoked   전에는 있었는데 지금 없음(업데이트·재서명 뒤 풀림)
 * @property {boolean} accessibilityRevoked
 *
 * @typedef {{mode: 'idle'}
 *   | {mode: 'capture', session: number, kind: 'region'|'window'|'record'|'fixed'|'freehand'|'scroll', startedMs: number}
 *   | {mode: 'draw', session: number, board: boolean, zoomLinked?: boolean, monitorId: number, startedMs: number}
 *   | {mode: 'liveZoom', session: number, monitorId: number, startedMs: number}} Mode
 *   draw = Alt+1 판서(board=false) · Alt+3 칠판(board=true). 그 모니터(monitorId) 오버레이 창만 DrawOverlay를 띄운다.
 *
 * @typedef {Object} RecordingState
 * @property {boolean} active
 * @property {number} elapsedMs
 * @property {'idle'|'picking'|'starting'|'recording'|'finalizing'} [phase]
 * @property {number} [bytes]
 * @property {number} [width]       영상 크기(짝수, 물리 px)
 * @property {number} [height]
 * @property {number} [fps]         30 | 60
 * @property {boolean} [micOn]
 * @property {boolean} [micSupported]
 * @property {PhysRect} [rect]      녹화 범위(시작 순간) — 빨간 꺾쇠 자리
 * @property {'monitor'|'region'|'window'} [target]  window = 창 추적(창이 움직여도 따라감)
 *
 * @typedef {Object} SetShortcutResult
 * @property {boolean} ok
 * @property {ShortcutStatus} status
 * @property {string} [reason]
 * @property {string[]} [suggestions]  줄마다 다른 추천 3개
 *
 * @typedef {'capture.region'|'capture.window'|'capture.desktop'|'capture.pickWindow'|'capture.fixed'|'capture.freehand'|'capture.scroll'|'capture.repeat'|'capture.delay'|'record.toggle'|'draw'|'zoom'|'board'|'pin.toggle'|'pin.releaseAll'|'draw.restore'|'folder.open'|'folder.openSaved'|'settings.open'|'firstRun.open'|'firstRun.closed'|'app.quit'|'snipaste.howto'
 *   |'folder.pick'|'logs.open'|'settings.export'|'capture.history.clear'|'capture.saveLast'|'capture.copyHex'|'pins.closeAll'|'pins.toggleVisibility'|'pins.fromClipboard'
 *   |'settings.close'|'popover.close'|'vault.toggle'|'island.ready'|'island.hidden'|'capture.cancel'|'capture.restore'|'capture.scrollFinish'|'capture.scrollCancel'|'draw.acceptSuggestion'|'draw.undo'|'capture.toDraw'
 *   |'record.stop'|'record.discard'|'record.recoverSave'|'record.recoverDelete'|'perm.screen'|'perm.accessibility'|'perm.microphone'|'app.relaunch'
 *   |'perm.refresh'|'settings.reveal'|'capture.active'|'capture.copyLast'|'capture.saveLastAs'|'capture.openLastSaved'|'capture.reopen'
 *   |'captureToast.hidden'|'captureToast.pause'|'captureToast.resume'|'folder.pickQuick'|'folder.openQuick'|'folder.resetQuick'
 *   |'wizard.open'|'wizard.rendered'|'wizard.step'|'wizard.complete'|'wizard.close'|'wizard.openSettings'|'wizard.relaunchForPerm'
 *   |'desktopShortcut.set'|'desktopShortcut.remove'
 *   |'update.check'|'update.open'|'update.install'|'update.relaunch'|'update.retry'|'update.cancel'|'update.snooze'|'update.hide'|'update.openReleaseNotes'|'update.openStore'
 *   |'pdf.open'|'diag.openFolder'
 *   |'timer.open'|'timer.new'|'timer.closeAll'
 *   |'settings.openShortcuts'|'shortcut.windowNotice.switch'|'shortcut.windowNotice.keep'|'shortcut.defaultsNotice.switch'|'shortcut.defaultsNotice.keep'
 *   |'fkey.verify'|'fkey.reset'|'fkey.openSettings'|'fkey.openLogi'} InkAction
 *   perm.screen·perm.accessibility = 맥 권한 요청 + 정확한 설정 칸 열기(M10) · app.relaunch = 다시 시작(화면 기록 반영)
 *   draw.acceptSuggestion·draw.undo = 판서 섬 단추([바꾸기]·[되돌리기]) → Rust가 'drawCommand' 이벤트로 오버레이 엔진에
 *   capture.cancel = 오버레이에서 Esc·우클릭(모드 끝, 정지 이미지 버림)
 *   capture.toDraw = 결과 섬 [판서로](3e-handoff): 방금 고른 범위가 꽉 차게 확대한 채 그 모니터 판서로(정지 프레임 재사용, ≤ 150 ms)
 *   folder.pick = 저장 폴더 [바꾸기](폴더 고르기 → output.folder) · logs.open = 로그 폴더 · settings.export = 내보내기(저장 대화)
 *   settings.close·popover.close·island.hidden = 창 닫기(앱 셸이 씀)
 *   record.toggle = 녹화 중이면 중지, 아니면 F3 범위 고르기 · record.stop·record.discard = 녹화 섬 [중지]·[버리기]
 *   record.recoverSave·record.recoverDelete = 시작 때 "끝나지 않은 녹화가 있어요" 섬의 [저장 시도]·[지우기]
 *
 * @typedef {Object} SettingChange
 * @property {string} path     'draw.width' 또는 'shortcuts.<칸 id>'
 * @property {any} before
 * @property {any} after
 *
 * @typedef {Object} ImportPick  가져오기 1단계(파일 고르기 → 바뀌는 항목)
 * @property {boolean} cancelled
 * @property {string} [path]
 * @property {boolean} [ok]
 * @property {string} [error]   "이 파일은 슉쇽 설정이 아니에요"
 * @property {SettingChange[]} [changes]
 * @property {string[]} [warnings]
 *
 * @typedef {Object} IslandEvent  화면 위 섬(R-UI-1·5)
 * @property {'result'|'problem'|'info'|'mode'|'off'|'end'} kind   end = 모드가 끝남 → 모드 섬을 거둠
 * @property {string} text
 * @property {string} [detail]
 * @property {{label: string, action: InkAction|'undo'}} [button]
 * @property {string} [variant]    region·window·record·security … (없으면 kind로)
 * @property {string} [mode]       모드 섬의 모드 이름(region·window·record) — 키 안내 둘째 줄 횟수 세기
 * @property {string} [value]      고정폭 값(크기 등)
 * @property {{key: string, label: string}[]} [hints]  둘째 줄 키 안내
 * @property {string} [thumbUrl]    결과 섬 썸네일(ink://thumb/…, 작은 BMP)
 * @property {string} [buttonKey]   단추 옆 키캡(예: 'Ctrl+S')
 * @property {'R'|'Y'|'G'|'O'|'B'|'L'|'W'|'K'} [penColor]  판서 섬(variant 'draw'·'board')의 지금 색 점
 * @property {string} [penHex]       보드 대비 보정 후 실제 표시 색('#RRGGBB')
 * @property {string} [penWidth]    판서 섬의 굵기('4px')
 * @property {boolean} [idleDim]    판서 섬 4초 무동작 40% 물러남
 * @property {boolean} [avoid]      커서가 섬 bbox+24px 안에 와서 위로 비켜 감
 * @property {{label: string, action: InkAction}} [chip]  추천 칩 하나(예: '#RRGGBB 복사' → 'capture.copyHex')
 * @property {{label: string, action: InkAction}} [secondaryButton]  주 단추 옆 보조 단추(결과 섬 [판서로] → 'capture.toDraw') — 누르면 run(action)
 * @property {string} [secondaryButtonKey]  보조 단추 옆 키캡(예: 'Alt+1') — 단추가 넘치면 생략
 * @property {number} [countdown]   지연 캡처 섬(variant 'delay')의 남은 초
 * @property {boolean} [micOff]     녹화 섬(variant 'record')의 마이크 꺼짐 아이콘
 * @property {number} [durationMs]  보이는 시간(ms) — 없으면 종류별 기본(권한 안내처럼 설정 앱을 다녀올 동안 남길 때)
 * @property {number} [monitorId]   모드 섬이 핀 고정될 대상 모니터 id
 *
 * @typedef {{x: number, y: number, w: number, h: number}} PhysRect  물리 px, 가상 화면 좌표
 *
 * @typedef {'native'|'logical1x'|'half'|'max1920'} ImageScaleMode
 *
 * @typedef {Object} SaveImageOverride  일회성(토스트/툴바) 이미지 저장 포맷·화질·배율 지정
 * @property {'png'|'jpg'|'webp'} [format]
 * @property {'sharp'|'balanced'|'compact'} [quality]
 * @property {ImageScaleMode} [scaleMode]
 *
 * @typedef {Object} CaptureToastEvent  우측 하단 캡처 완료 프리뷰 카드(시안 C 최종)
 * @property {number} id
 * @property {'copy'|'save'|'both'|'unsaved'} kind
 * @property {'region'|'quickScreen'|'activeWindow'|'windowPick'|'lastRange'|'desktop'|'fixed'|'freehand'|'scroll'|'pin'} source
 * @property {number} width
 * @property {number} height
 * @property {string} [thumbUrl]
 * @property {string} [hex]
 * @property {string} [savedPath]
 * @property {string} [savedName]
 * @property {number} [savedBytes]
 * @property {'png'|'jpg'|'webp'} [format]
 * @property {'sharp'|'balanced'|'compact'} [quality]
 * @property {ImageScaleMode} [scaleMode]
 * @property {boolean} [canScale1x]
 * @property {string} targetFolder
 * @property {boolean} fellBackPictures
 * @property {boolean} occludedIncluded
 * @property {boolean} morphed
 * @property {boolean} canDraw
 * @property {string} [drawKey]
 * @property {'off'|'3s'|'5s'|'10s'|'15s'|'stay'} duration
 *
 * @typedef {Object} AfterimageEvent  확정 직후 고른 자리 주황 잔상 0.4초(R-CAP-26)
 * @property {number} session
 * @property {PhysRect} rect
 * @property {number} durationMs
 * @property {number} [monitorId]   이 알림을 받는 오버레이 창의 모니터(Rust가 창마다 emit_to)
 * @property {{x: number, y: number, w: number, h: number}} [css]  그 창 기준 CSS 사각형 — 없으면 화면이 rect를 직접 바꾼다
 * @property {number} [token]       세대(늦게 끝난 타이머가 새 잔상을 지우지 않게)
 * @property {boolean} [flash]      true = 즉시 캡처(F2 등) 셔터 플래시
 *
 * @typedef {'copy'|'save'|'quickSave'|'pin'|'saveAs'} CommitAction
 *
 * @typedef {Object} CaptureCommitRequest  캡처 주석(4.9): 주석이 있는 범위의 결과를 내기 전 Rust의 부탁
 * @property {number} session
 * @property {number} seq          답에 그대로 돌려줄 순번(늦은 답 거르기)
 * @property {CommitAction} action
 * @property {PhysRect} rect       결과 범위(물리 px) — 주석 층은 rect.w × rect.h
 *
 * @typedef {{x: number, y: number, w: number, h: number, block: number}} MosaicRect  결과 그림 기준 물리 px(왼쪽 위 = 범위 왼쪽 위), block = 칸(물리 px)
 *
 * @typedef {Object} CaptureCommitMeta  주석 층 답의 머리
 * @property {number} session
 * @property {number} seq
 * @property {CommitAction} action
 * @property {number} [monitorId]  답을 보낸 오버레이 창의 모니터 id
 * @property {number} w            주석 층 크기(층이 없으면 0)
 * @property {number} h
 * @property {MosaicRect[]} mosaics
 * @property {boolean} [failed]
 *
 * @typedef {Object} OverlayMonitor
 * @property {number} id
 * @property {PhysRect} bounds
 * @property {PhysRect} work
 * @property {number} scale         1 = 100%, 1.5 = 150%
 * @property {boolean} primary
 * @property {string} [frameUrl]    정지 이미지(BMP, 물리 px 그대로). <img crossorigin="anonymous">로 — 캔버스 픽셀 읽기 가능
 *
 * @typedef {Object} OverlaySession  F1·F2·F3 진입 한 번(정지 스냅숏)
 * @property {number} session
 * @property {'region'|'window'|'record'|'fixed'|'freehand'|'scroll'} kind
 * @property {OverlayMonitor[]} monitors   오버레이 창마다 자기 monitor id 것만 그림
 * @property {{x: number, y: number}} cursor  단축키 순간 커서(물리 px)
 * @property {boolean} nativeFrame  true = 네이티브 창이 이미 정지 화면(50% 어둡게 + 강조만 밝게)을 그림 →
 *   UI는 이미지·어둡게를 깔지 않고 투명 층(테두리·꺾쇠·확대경·크기)만. 이미지는 확대경용으로 늦게 읽음
 * @property {boolean} [singleSurface]  true = A-1 단일 표면(네이티브는 순수 원본만, WebView가 스크림·틀·꺾쇠 전담)
 * @property {boolean} [magnetEnabled]  자동 맞춤(`capture.magnet`) 활성화 여부
 * @property {number} [epoch]           모니터 구성·오버레이 epoch 세대
 * @property {PhysRect} [highlight] 첫 강조(물리 px) — 진입 순간 = 커서 모니터 전체(F1·F3), F2 = 커서 아래 창
 * @property {[number,number]} [fixedSize] 고정 영역의 물리 픽셀 크기
 * @property {any} [restoredAnnotations]  버린 주석 되살리기(R2-UNDO-1): 복원할 주석 스냅숏 목록
 *
 * @typedef {{session:number, monitorId:number, serial:number, pressId?:number}} CaptureInputOrder
 *   serial은 해당 세션·창의 전송 순번, pressId는 놓기·취소와 확정 보기에 이어지는 누름 식별자다.
 *
 * @typedef {Object} CaptureGestureContext
 * @property {number} session
 * @property {number} gestureId
 * @property {number} baseSeq
 * @property {'armed'|'drag'|'adjust'} mode
 * @property {any} [grip]
 * @property {{x: number, y: number}} down
 * @property {{x: number, y: number}|null} [anchor]
 * @property {PhysRect|null} [base]
 * @property {{x: number, y: number}|null} [from]
 * @property {{xs: number[], ys: number[], rects?: PhysRect[]}} edges
 * @property {{x: number|null, y: number|null}} snapState
 * @property {PhysRect} virtualBounds
 * @property {number} layoutVersion
 *
 * @typedef {Object} CaptureView  고르기 상태(Rust가 정함 → 모든 오버레이·섬이 같은 것을 그림)
 * @property {number} session
 * @property {'hover'|'drag'|'confirmed'} phase   hover = 인식 강조 · drag = 직접 그리기 · confirmed = 클릭으로 확정(손잡이·방향키)
 * @property {PhysRect|null} rect                  지금 범위(물리 px). 네이티브 정지 화면은 이미 이 자리를 밝게 뚫어 둠
 * @property {string[]} path                        사슬 이름(큰 것 → 작은 것, 예: ['창','표','2행']) — 창 제목·글자는 담지 않음
 * @property {number} level                         path 중 지금 단계(흰색으로)
 * @property {{x1:number,y1:number,x2:number,y2:number}[]} guides  자석이 붙은 변의 안내선(물리 px)
 * @property {boolean} magnet                       false = Alt로 자석 끔(섬에 "자석 끔")
 * @property {boolean} cursorIncluded               ` 키 — 크기 배지에 "커서 포함"
 * @property {boolean} help                         ? 키 — 섬 키 안내 둘째 줄을 강제로 보임
 * @property {number} [edgeBump]                    휠이 인식 사슬 끝에 닿은 횟수(바뀌면 테두리를 한 번 튕김)
 * @property {-1|1} [edgeDir]                       마지막 튕김 방향: -1 = 더 넓히려 함, 1 = 더 좁히려 함
 * @property {number[]} [targetMonitors]            이 view를 받아야 할 대상 모니터 id 목록(합집합)
 * @property {number} [seq]                         이 view에 반영된 마지막 입력 seq
 * @property {number} [gestureId]                   현재 또는 마지막으로 끝낸 누름의 식별자
 * @property {number} [gestureSeq]                  서버 단조 제스처 순번(멀티 모니터 간 역전 방지)
 * @property {{x: number|null, y: number|null}} [snapState]  서버 자석 상태(reconcile 기준)
 * @property {{x: number, y: number}} [cursor]      최근 커서(물리 px)
 * @property {CaptureGestureContext} [gesture]      제스처 진입 문맥
 * @property {{rect: PhysRect, label: string, score: number, sources: string, current: boolean, hidden: boolean}[]} [evidence]  숨은 설정 capture.evidence — 사슬 마디(작은 것 → 큰 것)의 근거·점수
 * @property {string | null} [annotTool]            지금 고른 주석 도구(세션 단위 — 모든 오버레이 창이 같은 도구를 쓴다)
 * @property {boolean} [annotCanUndo]               세션 전체 주석 실행 취소 가능 여부
 * @property {boolean} [annotCanRedo]               세션 전체 주석 다시 실행 가능 여부
 *
 * @typedef {{kind:'view', view: CaptureView} | {kind:'gesture', gesture: CaptureGestureContext}} CaptureStreamEvent
 *
 * @typedef {{type:'move', x:number, y:number}
 *   | {type:'moveBatch', session?:number, gestureId?:number, samples: Array<{x:number, y:number, alt?:boolean, shift?:boolean, seq?:number}>}
 *   | {type:'wheel', dy:-1|1}
 *   | {type:'down'|'up'|'dblclick', x:number, y:number, button:0|2}
 *   | {type:'gestureDown', x:number, y:number, button:0|2, alt?:boolean, shift?:boolean, seq?:number, gestureId?:number}
 *   | {type:'gestureUp', x:number, y:number, button:0|2, alt?:boolean, shift?:boolean, seq?:number, gestureId?:number, tailMoves?: Array<{x:number, y:number, alt?:boolean, shift?:boolean, seq?:number}>}
 *   | {type:'alt', down:boolean, seq?:number, gestureId?:number}
 *   | {type:'shift', down:boolean, seq?:number, gestureId?:number}
 *   | {type:'cancelGesture', gestureId?:number}
 *   | {type:'magnifierReady', session:number, monitorId:number, ready:boolean}
 *   | {type:'sceneApplied', session:number, monitorId:number, seq:number, kind:string}
 *   | {type:'syncMetrics', session:number, monitorId:number, summary: any}
 *   | {type:'key', key:string, code:string, ctrl:boolean, shift:boolean, alt:boolean, meta?:boolean}
 *   | {type:'command', name:'copy'|'save'|'quickSave'|'pin'|'cancel'|'eyedropper-on'|'eyedropper-off'|'magnifier-rgb'|'magnifier-hex'}
 *   | {type:'saveWith', opts: SaveImageOverride}
 *   | {type:'saveAs'}
 *   | {type:'annotTool', tool:string|null}
 *   | {type:'annotHistory', dir:'undo'|'redo'}
 *   | {type:'finishCustom', session:number, points:Array<{x:number,y:number}>}
 *   | {type:'annotHistorySync', monitorId:number, undoDepth:number, redoDepth:number}} CaptureInput
 *   command = 선택 툴바 단추(R-CAP-27) — 키와 같은 결과(Rust가 판단). meta = 맥 Cmd.
 *   좌표는 물리 px(가상 화면) = monitor.bounds + client × scale. wheel dy = -1 위(넓히기·부모) / 1 아래(좁히기·자식).
 *   key는 e.key와 e.code를 같이(한글 입력 중에도 code로 판단). Esc·우클릭·Enter 등 판단은 모두 Rust가 한다.
 *
 * @typedef {Object} LiveZoomState  실시간 확대 HUD(Alt+2, 04 S13 · R-ZOOM-6) — 'zoom' 이벤트, 끝나면 null.
 *   InkState.mode = {mode:'liveZoom', session, monitorId, startedMs}. 좌표는 모두 Rust가 정한다.
 * @property {number} session
 * @property {number} monitorId
 * @property {string} monitorLabel   위치 지도 이름('모니터 1', 배치 순서 — 창 제목 없음)
 * @property {number} scale          1.0 ~ 8.0 (0.1× 격자 · 기본 시작 1.2×)
 * @property {string} scaleLabel     섬·배지 글자('×1.2', '×2.0')
 * @property {{x: number, y: number, w: number, h: number}} viewport  위치 지도 0..1(원본 사각형 / 모니터)
 * @property {number} [monitorScale]  커서 표본의 모니터 배율(물리 px / 논리 px). 생략하면 웹뷰와 같은 배율
 * @property {{x: number, y: number}} [cursorCss]  모니터 원점 기준 논리 px. 확대 화면 밖이면 없음
 * @property {'brackets'|'ring'|'drop'|'pill'|'pulse'} [cursorStyle]  설정 zoom.cursorStyle
 * @property {boolean} showMinimap   설정 zoom.minimap
 * @property {boolean} [locked]      좌클릭으로 화면 고정 중인지
 * @property {number} [sampleT]      cursorCss를 만든 커서를 Rust가 읽은 벽시계 시각(epoch ms, 소수). HUD 지연 보상 기준 — 없거나 0이면 보상하지 않는다
 *
 * @typedef {| {type:'wheel', dy:number, session?:number, cursor?:{x:number, y:number}}
 *   | {type:'scroll', notches:number, session?:number, cursor?:{x:number, y:number}}
 *   | {type:'lock', session?:number, cursor?:{x:number, y:number}}
 *   | {type:'unlock', session?:number, cursor?:{x:number, y:number}}
 *   | {type:'key', slot:'z-exit'}
 *   | {type:'exit', session?:number}} ZoomInput
 *   실시간 확대 입력(미리보기·HUD). wheel dy = 음수 위(더 확대) / 양수 아래(덜 확대), 한 칸 = 0.1×(격자 위, 1×~8×).
 *   scroll = 트랙패드 같은 연속 스크롤(칸의 소수배, 격자 없이). lock/unlock = 좌클릭 고정 / 우클릭 해제.
 *   실제 앱의 휠·클릭은 Rust 돋보기 훅이 받는다(확대 모니터 안 세로 휠·클릭, Shift+휠은 아래 앱으로).
 */

// ───────────── 판서·칠판(A §2.5) ─────────────
// 경계: 포인터·획 보정·렌더·실행 취소는 웹뷰(inkEngine.js + DrawCanvas)가, 진입 캡처·보관·복원 판정·
// 클립보드/파일·섬·시스템 사건 종료는 Rust가 맡는다. 판서 문서는 웹뷰에만 있으므로 Rust가 먼저 끝낸 경우
// (같은 키·다른 모드 키·잠금·화면 구성 변경) 화면은 그 세션으로 drawFinish를 한 번 더 보내 보관한다(늦은 끝).

/**
 * @typedef {{s: number, tx: number, ty: number}} DrawViewTransform  확대 s(1~8)·이동(CSS px, ≤ 0) — A §2.1
 * @typedef {'none'|'same'|'rescaled'|'differentMonitor'} KeptCompat  보관 판서를 이 모니터에 불러올 수 있는지(02 §3.6)
 *
 * @typedef {Object} DrawSession  판서 한 번(`draw` 이벤트) — 상태(mode: draw)보다 먼저 온다
 * @property {number} session
 * @property {boolean} board                 false = Alt+1 판서(정지 화면 위), true = Alt+3 칠판(frameUrl 없음)
 * @property {OverlayMonitor} monitor        대상 모니터(bounds·scale·frameUrl). frameUrl = 그 순간 BMP(물리 px) — <img crossorigin="anonymous">
 * @property {string} layoutFingerprint      진입 순간 모니터 구성 지문
 * @property {DrawViewTransform} initialView 시작 확대·이동(기본 {s:1,tx:0,ty:0}) — 실시간 확대 중 Alt+1이면 그 확대 그대로(5.3),
 *   결과 섬 [판서로]면 고른 범위가 화면 88%에 꽉 차게(3e-handoff)
 * @property {boolean} restoreOnOpen         true면 열자마자 drawRestore(Alt+Shift+1). 판서 중 다시 누르면 같은 세션이 true로 한 번 더 온다
 * @property {boolean} [resumeOnOpen]        true면 열자마자 drawRestore로 F1 일시 정지 전 상태 복원(안내 없음)
 * @property {boolean} hasKept               보관 판서가 있음
 * @property {KeptCompat} keptCompatible
 * @property {{x: number, y: number}} cursor 단축키 순간 커서(물리 px)
 * @property {boolean} [zoomLinked]  Alt+2 실시간 확대에서 좌클릭/Alt+1로 연동 진입한 판서인지
 * @property {boolean} [deferRightClickUp]  macOS 무권한 환경에서 우클릭 복귀를 pointerup에 발송할지
 * @property {string} [boardTemplate]        칠판 기본 템플릿 ID('white-dot' 등 10종)
 * @property {boolean} [autoInkColor]        칠판 자동 색 추천 사용 여부
 * @property {string} [initialDrawColor]     일반 판서 기본 색 코드('R' 등)
 * @property {string} [initialAction]        실시간 확대 중 단축키로 전환된 초기 액션('element'|'number'|'check')
 *
 * @typedef {Object} KeptInk  보관 판서(메모리 한 장, 디스크에 쓰지 않음) — 모니터·지문·크기·배율은 Rust가 세션에서 채움
 * @property {number} monitorId
 * @property {string} layoutFingerprint
 * @property {number} physW
 * @property {number} physH
 * @property {number} scale          보관할 때 배율. Rescaled면 문서 비율 = (bounds.w / scale) / (physW / kept.scale)
 * @property {boolean} [board]       칠판에서 보관함
 * @property {any} document          InkDocument JSON v1(A §2.2)
 *
 * @typedef {Object} DrawFinishPayload
 * @property {number} session
 * @property {'exit'|'returnToZoom'} [action]  생략 시 'exit'
 * @property {boolean} keep          보관할지(설정 draw.keep이 꺼져 있으면 Rust가 무시)
 * @property {{document: any}} [kept]  항목이 1개 이상일 때만 보관됨(다른 필드는 Rust가 채움)
 * @property {DrawViewTransform} [view]  returnToZoom 시 현재 DrawCanvas 뷰 변환
 *
 * @typedef {{status: KeptCompat, kept?: KeptInk, resume?: any}} DrawRestoreResult  kept는 same·rescaled일 때, resume은 F1 복귀 시
 *
 * @typedef {Object} DrawCaptureRequest
 * @property {number} seq
 * @property {number} session
 * @property {number} monitorId
 * @property {'region'|'quickScreen'} kind
 *
 * @typedef {Object} DrawCaptureReplyHeader
 * @property {number} seq
 * @property {number} session
 * @property {boolean} ok
 * @property {number} [w]
 * @property {number} [h]
 * @property {boolean} [zoomed]
 * @property {boolean} [board]
 * @property {'rgba'|'bgra'} [format]
 * @property {any} [resume]
 *
 * @typedef {Object} DrawExportMeta  확대 중이어도 늘 모니터 전체(물리 해상도 그대로) — w·h가 대상 모니터 물리 크기와 다르면 거절
 * @property {number} w              물리 px = session.monitor.bounds.w
 * @property {number} h              = session.monitor.bounds.h
 * @property {number} [session]      있으면 지금 세션일 때만 받음
 * @property {'rgba'|'bgra'} [format] 기본 rgba(캔버스 getImageData 그대로)
 * @property {number} [ticket]       입력 시점 `drawExportReserve`로 예약한 순번 티켓
 * @property {string} [attribution]  CC-BY 요소 출처 표기 문자열(PNG XMP 기록용)
 *
 * @typedef {Object} DrawIslandPatch  판서 섬 한 줄(보낸 것만 바뀜)
 * @property {number} [session]
 * @property {'R'|'Y'|'G'|'O'|'B'|'L'|'W'|'K'} [color]
 * @property {string} [penHex]      보드 대비 보정 후 실제 표시 색('#RRGGBB')
 * @property {'pen'|'marker'|'text'|'select'|'eraser'|'pan'} [tool]
 * @property {number} [widthPx]      화면 기준 굵기 1~30
 * @property {number} [zoom]         1~8
 * @property {number} [pageIndex]
 * @property {number} [pageCount]
 * @property {string} [background]
 * @property {boolean} [idleDim]     4초 무동작 40% 물러남
 * @property {boolean} [avoid]       커서가 섬 bbox+24px 안에 와서 위로 비켜 감
 * @property {string} [notice]       보정·안내 한 줄('수평으로 맞췄어요' 등)
 * @property {'undo'} [noticeAction]  안내에 [되돌리기] 단추(모두 지우기 뒤) → drawCommand 'undo'
 * @property {string | null} [suggestion]  멈춤 도형 제안 글 — 조각마다 보낸다(없으면 걷힘). 섬 [바꾸기] → drawCommand 'acceptSuggestion'
 *
 * @typedef {{n: number, p50: number, p95: number, max: number, over50?: number, maxIndex?: number, maxKind?: 'down'|'move'}} PenSample  소프트웨어 펜 지연(ms) — M5
 *
 * @typedef {{session: number, command: 'acceptSuggestion'|'undo'}} DrawCommand  섬 단추 → 그 세션 오버레이의 엔진
 *
 * @typedef {{session: number, monitorId: number, command: 'undo'|'redo'|'eyedropper-on'|'eyedropper-off'}} CaptureCommand  캡처 주석 실행 취소·다시 실행·스포이드 상태 동기화 → 해당 모니터 오버레이 창
 *
 * @typedef {Object} StorageStats
 * @property {string} folder
 * @property {number} imageCount
 * @property {boolean} exists
 */

/**
 * @typedef {'available'|'downloading'|'verifying'|'ready'|'applying'|'error'} UpdateStatus
 * @typedef {'win-exe'|'win-portable'|'win-msix'|'win-unpackaged'|'mac-app'} UpdateChannel
 * @typedef {'done'|'active'|'wait'|'error'} UpdateStepState
 *
 * @typedef {Object} UpdateNoteItem
 * @property {'feature'|'polish'|'speed'|'fix'} category
 * @property {string} title
 * @property {string} summary
 *
 * @typedef {Object} UpdateNotes
 * @property {string[]} highlights
 * @property {string[]} changes
 * @property {UpdateNoteItem[]} [items]
 * @property {number} [totalCount]
 *
 * @typedef {Object} UpdateProgress
 * @property {number} percent
 * @property {number} downloadedBytes
 * @property {number} totalBytes
 * @property {number} [speedBytesPerSec]
 * @property {number | null} [etaSeconds]
 *
 * @typedef {Object} UpdateSteps
 * @property {UpdateStepState} feed
 * @property {UpdateStepState} download
 * @property {UpdateStepState} verify
 * @property {UpdateStepState} apply
 *
 * @typedef {Object} UpdateError
 * @property {string} step
 * @property {string} message
 *
 * @typedef {Object} UpdateCheckFinished
 * @property {string} requestId
 * @property {'latest'|'available'|'active'|'deferred'|'rateLimited'|'failed'|'storeManaged'|'cancelled'} outcome
 * @property {number} [retryAfterSecs]
 *
 * @typedef {Object} UpdateState
 * @property {number} [revision]
 * @property {string} [offerId]
 * @property {'install'|'downloadPortable'|'openRelease'} [actionKind]
 * @property {UpdateStatus} status
 * @property {UpdateChannel} channel
 * @property {string} currentVersion
 * @property {string} nextVersion
 * @property {string} [releaseDate]
 * @property {number} [sizeBytes]
 * @property {'trusted'|'verified'|'failed'} [signatureState]
 * @property {string} [releaseUrl]
 * @property {UpdateNotes | string[]} [notes]
 * @property {UpdateProgress} [progress]
 * @property {UpdateSteps} [steps]
 * @property {UpdateError | null} [error]
 *
 * @typedef {'frosted-tahoe'|'obsidian-glass'|'butter-note'|'mist-slate'|'studio-window'|'sage-botanical'|'lavender-mist'} PinThemeId
 * @typedef {'auto'|'theme'|'none'} PinImageFrame
 *
 * @typedef {{kind:'image', w:number, h:number, url:string, displayPending?:boolean, displayRev?:number, zoom:number, baseW:number, baseH:number, naturalW?:number, naturalH?:number, hasAlpha:boolean, themeId:PinThemeId, imageFrame:PinImageFrame, layoutRev:number}
 *   | {kind:'color', hex:string, rgb:string, r:number, g:number, b:number, a:number, zoom:number, baseW:number, baseH:number, naturalW?:number, naturalH?:number, themeId:PinThemeId, imageFrame:PinImageFrame, layoutRev:number}
 *   | {kind:'text', text:string, truncatedLines:number, truncatedChars:boolean, awaitFit:boolean, zoom:number, baseW:number, baseH:number, naturalW?:number, naturalH?:number, themeId:PinThemeId, imageFrame:PinImageFrame, layoutRev:number}} PinView
 *
 * @typedef {Object} TelemetryPreviewItem
 * @property {string} [uuid] 재전송 중복 제거용 이벤트별 무작위 UUID
 * @property {string} event
 * @property {string} distinct_id
 * @property {string} timestamp
 * @property {Record<string, any>} properties
 *
 * @typedef {Object} TelemetryPreviewSnapshot
 * @property {boolean} enabled
 * @property {string} channel
 * @property {string} environment
 * @property {string} endpoint
 * @property {TelemetryPreviewItem[]} items
 *
 * @typedef {Object} AdminStatsStatus  관리자 통계 키 파일 상태(키 값은 담지 않음)
 * @property {boolean} supported  이 빌드에 조회 기능이 있는지
 * @property {boolean} present  키 파일이 있는지(있으면 설정창에 통계 탭을 보임)
 * @property {boolean} ready  조회 가능한지
 * @property {string} [problem]  NOT_CONFIGURED | KEY_FILE_INVALID | UNSUPPORTED
 * @property {string} [projectId]
 * @property {string} [keyPath]
 *
 * @typedef {Object} AdminStatsSavedReport  관리자 통계 보고서 저장 결과
 * @property {boolean} saved  저장했으면 true, 저장 대화상자에서 취소하면 false
 * @property {string} [path]  저장한 파일 경로
 *
 * @typedef {Object} AdminStatsQueryResult
 * @property {any[][]} [results]
 * @property {boolean} [is_cached]
 * @property {string} [last_refresh]
 * @property {boolean} [hasMore]
 * @property {any} [error]
 * @property {any} [query_status]
 *
 * @typedef {Object} PinTextUpdateResult
 * @property {string} text
 * @property {number} truncatedLines
 * @property {boolean} truncatedChars
 * @property {boolean} trimmedBytes
 *
 * @typedef {Object} VaultColorMeta
 * @property {string} hex
 * @property {string} rgb
 * @property {number} r
 * @property {number} g
 * @property {number} b
 * @property {number} a
 *
 * @typedef {Object} VaultImageMeta
 * @property {number} width
 * @property {number} height
 * @property {'webp'|'png'} format
 * @property {boolean} hasAlpha
 * @property {string} thumbUrl
 * @property {string} blobUrl
 *
 * @typedef {Object} VaultEntry
 * @property {string} id
 * @property {'text'|'url'|'color'|'image'} kind
 * @property {number} createdAt
 * @property {number} updatedAt
 * @property {boolean} pinned
 * @property {number} bytes
 * @property {string} preview
 * @property {string} [text]
 * @property {boolean} truncated
 * @property {VaultColorMeta | null} [color]
 * @property {VaultImageMeta | null} [image]
 *
 * @typedef {Object} VaultSnapshot
 * @property {boolean} enabled
 * @property {boolean} paused
 * @property {number | null} [pausedUntil]
 * @property {boolean} pauseIndefinite
 * @property {boolean} accessDenied
 * @property {number} totalBytes
 * @property {number} maxItems
 * @property {number} pinnedCount
 * @property {boolean} autoPaste
 * @property {'session'|'24h'|'7d'|'manual'} retention
 * @property {boolean} [storageDegraded]
 * @property {VaultEntry[]} entries
 *
 * @typedef {{ ok: boolean, autoPasted: boolean }} VaultCopyResult
 *
 * @typedef {{ x: number, y: number, width: number, height: number, physX: number, physY: number }} WindowOuterBounds
 *
 * @typedef {Object} ObservedWindowHandle
 * @property {string} label
 * @property {() => Promise<WindowOuterBounds | null>} readBounds
 * @property {() => Promise<void>} minimize
 * @property {() => Promise<void>} close
 * @property {() => void} dispose
 *
 * @typedef {Object} InkClient
 * @property {() => Promise<InkState>} getState
 * @property {() => Promise<string | null>} [takePendingSettingsTab]  설정 창 UI 마운트 후 대기 중이던 초기 탭을 가져오고 준비 완료를 알림
 * @property {() => Promise<StorageStats>} [getStorageStats]  저장 폴더 내 저장된 캡처 이미지 개수 조회
 * @property {(path: string, value: any) => Promise<{ok: boolean, error?: string, state: InkState}>} updateSetting
 * @property {(id: string, combo: string) => Promise<SetShortcutResult>} setShortcut
 * @property {(id: string, combo: string) => Promise<{status: ShortcutStatus, reason?: string}>} previewShortcut  누르는 동안 미리 판정(등록 안 함)
 * @property {(group: string) => Promise<InkState>} resetShortcutGroup
 * @property {() => Promise<{ok: boolean, state: InkState}>} undo   설정 창 안 Ctrl+Z
 * @property {(enabled: boolean) => Promise<InkState>} setHotkeysEnabled
 * @property {() => Promise<string[]>} [systemFonts]  이 컴퓨터 글꼴 집 이름(글꼴 고르기 R2-TXT-4) — 화면에만 쓰고 로그에 남기지 않는다
 * @property {() => Promise<Array<{id: string, label: string}>>} [audioInputs]  이 컴퓨터 마이크 장치 목록(설정 › 녹화) — 화면에만 쓰고 로그에 남기지 않는다
 * @property {(place: string) => Promise<void>} [textFocus]  글 상자 초점 전환 알림(입력기 문맥 정렬)
 * @property {(handlers?: { signal?: AbortSignal, onResized?: () => void, onMoved?: () => void }) => Promise<ObservedWindowHandle | null>} [observeWindowBounds]  현재 창 위치·크기 변경 구독 및 창 제어 핸들
 * @property {(bytes: Uint8Array, name: string) => Promise<boolean>} [savePdf]  화면이 만든 PDF(내 단축키 한 장)를 저장 대화상자로 저장 — 저장하면 true, 취소 false(R2-PDF). 없는 클라이언트는 Blob 내려받기로 대신
 * @property {(active: boolean) => Promise<void>} [shortcutCapture]  설정 › 단축키 녹화 칸이 키를 받는 동안 전역 키를 조용히 푼다(true)·다시 등록(false). 없는 클라이언트는 그냥 건너뛴다(R2-KEY-REC)
 * @property {(action: InkAction, id?: number, opts?: { offerId?: string, requestId?: string }) => Promise<void>} run
 * @property {(toastId?: number | null, opts?: SaveImageOverride | null, saveAs?: boolean) => Promise<void>} [saveLastWith]  최근 캡처(또는 해당 토스트) 일회성 포맷·화질·배율 지정 저장(`saveAs`면 다른 이름으로 저장)
 * @property {(focusable: boolean) => Promise<void>} [setCaptureToastFocusable]  우측 하단 토스트 창 포커스 가능 여부 전환(옵션 패널 키보드 접근)
 * @property {(bounds: {x: number, y: number, width: number, height: number} | null) => Promise<void>} [reportIslandBounds]  섬 전용 창 안의 본체 위치·숨김
 * @property {(bounds: {x: number, y: number, width: number, height: number} | null) => Promise<void>} [reportCaptureToastBounds]  우측 하단 프리뷰 카드 창 안 본체 위치·숨김
 * @property {(rects: Array<{x: number, y: number, width: number, height: number}> | null) => Promise<void>} [reportPinToolbarBounds]  외부 서식 팝업 창 안 본체·서브팝오버 히트 사각형 목록
 * @property {() => Promise<ImportPick>} previewImport   가져오기: 파일 고르기 + 바뀌는 항목(저장 안 함)
 * @property {(path: string) => Promise<{ok: boolean, error?: string, state: InkState}>} applyImport  시트 [가져오기] — 되돌리기 1건
 * @property {() => Promise<InkState>} resetAll   모두 처음으로(확인 시트 뒤)
 * @property {(session: number, ui?: {monitorId?: number, epoch?: number, loadMs?: number, paintMs?: number}) => Promise<void>} overlayReady  오버레이가 정지 이미지를 **그린 뒤**(load + 다음 프레임) — 진입 계측 M1. ui = 모니터·세대·세션 알림→load, load→그림(선택)
 * @property {(monitorId: number, handler: (ev: CaptureStreamEvent) => void) => Promise<() => void>} [subscribeCaptureChannel]  고빈도 캡처 동기화 채널(Tauri Channel) 구독
 * @property {(id: number) => Promise<PinView | null>} pinInfo  캡처 핀(R-CAP-29) · 클립보드 붙이기 창이 처음 묻는 것
 * @property {(id: number, action: 'close'|'closeAll'|'hideAll'|'copy'|'copyRgb'|'save'|'drag'|'dragEnd'|'menu'|'focus') => Promise<void>} pinAction  핀 동작(drag = 끌어 옮기기 시작, dragEnd = 놓기, menu = 오른쪽 클릭 메뉴, focus = 편집 포커스 획득)
 * @property {(id: number, dy: -1|1, fx: number, fy: number) => Promise<number | null>} pinZoom  휠 한 칸 확대(-1)·축소(1), 커서 자리 = 창 안 비율 → 새 배율(%)
 * @property {(id: number, width: number, height: number) => Promise<void>} [pinFit]  텍스트 핀 WebView 실측 크기 반영(1회 배치·표시)
 * @property {(id: number, layoutRev: number, width: number, height: number) => Promise<void>} [pinReflow]  테마·프레임 변경 후 텍스트 핀 제자리 실측 크기 반영
 * @property {(id: number, dir: 'n'|'s'|'e'|'w'|'ne'|'nw'|'se'|'sw', insets?: {left: number, right: number, top: number, bottom: number}, direct?: boolean) => Promise<{ok: boolean, direct: boolean} | boolean>} [pinResizeStart]
 * @property {(id: number, shiftFree: boolean) => Promise<{w: number, h: number, scalePct: number, snapped100: boolean, aspectFree: boolean} | null>} [pinResizeStep]
 * @property {(id: number) => Promise<{w: number, h: number, zoom: number} | null>} [pinResizeEnd]
 * @property {(id: number) => Promise<{w: number, h: number, zoom: number} | null>} [pinResetSize]
 * @property {(id: number, text: string) => Promise<void>} [pinCopyText]
 * @property {(id: number) => Promise<string | null>} [pinFullText]  잘린 텍스트 핀 편집 진입 시 전체 원문 조회
 * @property {(id: number, text: string) => Promise<PinTextUpdateResult>} [pinUpdateText]  텍스트 핀 본문 편집 동기화
 * @property {(pinId: number, payload: any) => Promise<number>} [pinToolbarOpen]
 * @property {(pinId: number, payload: any) => Promise<void>} [pinToolbarSync]
 * @property {(pinId?: number) => Promise<void>} [pinToolbarClose]
 * @property {(sessionSeq: number, cmd: any) => Promise<void>} [pinToolbarCommand]
 * @property {(sessionSeq: number, barW: number, barH: number, subOpen: boolean, subW?: number, subH?: number) => Promise<void>} [pinToolbarLayout]
 * @property {(sessionSeq: number, focusable: boolean) => Promise<void>} [pinToolbarSetFocusable]
 * @property {(sessionSeq: number, resetToAuto?: boolean) => Promise<void>} [pinToolbarDragStart]
 * @property {(sessionSeq: number) => Promise<void>} [pinToolbarDragStep]
 * @property {(sessionSeq: number) => Promise<void>} [pinToolbarDragEnd]
 * @property {(input: CaptureInput & {order?: CaptureInputOrder}) => Promise<{gestureId:number} | null | void>} captureInput  오버레이 입력 전달(포인터 이동은 rAF로 묶어 프레임당 한 번). 결과는 'capture' 이벤트로
 * @property {(session: number, signal: AbortSignal) => Promise<ImageBitmap | null>} [drawFrame] 윈도우 웹뷰 공유 원본
 * @property {(session: number, paintMs?: number, loadMs?: number, renderMs?: number) => Promise<void>} drawReady  판서 배경을 그린 뒤 — 진입 계측 `mode enter draw [N ms]`(M4)
 * @property {(payload: DrawFinishPayload, summary?: Record<string, any>) => Promise<void>} drawFinish  판서 끝(Esc·우클릭 1×) · Rust가 먼저 끝낸 세션의 늦은 끝
 * @property {(event: string, payload?: Record<string, any>) => Promise<void>} [analyticsTrack]  웹뷰 전용 익명 도구/UI 사용 통계 송신
 * @property {() => Promise<TelemetryPreviewSnapshot>} [getTelemetryPreview]  최근 기록된 익명 통계 항목 미리보기 조회
 * @property {() => Promise<AdminStatsStatus>} [adminStatsStatus]  관리자 통계 키 파일 상태(통신 없음)
 * @property {(sql: string, force?: boolean) => Promise<AdminStatsQueryResult>} [adminStatsQuery]  관리자 통계 HogQL 조회 1건(실패 시 {code, retryable, status?, retryAfterMs?, hint?}로 거부)
 * @property {(fileName: string, data: Uint8Array | ArrayBuffer | string) => Promise<AdminStatsSavedReport>} [adminStatsSaveReport]  관리자 통계 보고서(.xlsx·.csv·.json, 20MB 이하)를 저장 대화상자로 저장. data는 바이트 또는 base64 문자열. 실패 시 {code, retryable}로 거부(BAD_FILE_NAME·TOO_LARGE·BUSY·WRITE_FAILED 등)
 * @property {(url: string) => Promise<void>} [adminStatsOpenLink]  허용한 바깥 주소(공식 사이트·키 파일 프로젝트의 분석 화면)만 기본 브라우저로 연다. 그 밖은 {code: 'BAD_LINK'}로 거부
 * @property {(session: number) => Promise<DrawRestoreResult>} drawRestore  Ctrl+Shift+R · restoreOnOpen · F1 복귀
 * @property {(action: 'copy'|'save'|'saveAs', w: number, h: number, session?: number) => Promise<{ok: boolean, ticket?: number, error?: string}>} [drawExportReserve]  입력 순간 비동기 내보내기 티켓 선예약
 * @property {(action: 'copy'|'save'|'saveAs', bytes: ArrayBuffer|ArrayBufferView, meta: DrawExportMeta) => Promise<{ok: boolean, name?: string, error?: string}>} drawExport
 *   합성 결과(배경 + 판서) 원본 바이트를 base64 없이(원본 바이트 IPC). bytes 길이 = w × h × 4
 * @property {(header: DrawCaptureReplyHeader, rgba?: Uint8Array | Uint8ClampedArray | null) => Promise<void>} [drawCaptureReady]  판서 중 F1/F2 합성 스냅숏 응답
 * @property {(patch: DrawIslandPatch) => Promise<void>} drawIsland
 * @property {(sample: PenSample) => Promise<void>} drawPenMetrics  로그 한 줄 `pen latency n=.. p50=.. p95=.. max=.. ms`
 * @property {(input: ZoomInput) => Promise<void>} zoomInput  실시간 확대 입력(휠·확대 안 키·끝). 결과는 'zoom'·'island' 이벤트로
 * @property {(session: number, monitorId: number, items: number, data?: any) => Promise<void>} [captureAnnotations]  캡처 주석(4.9 · R2-UNDO-1): 이 창의 주석 개수와 되살리기용 직렬화 데이터. 0개면 결과는 지금 경로 그대로
 * @property {(meta: CaptureCommitMeta, rgba: Uint8Array | Uint8ClampedArray | null) => Promise<void>} [captureCommitAnnotated]  'captureCommit' 부탁의 답 — 투명 주석 층(곧은 알파 RGBA, getImageData 그대로) + 모자이크 사각형. Rust가 원본에 합성
 * @property {(opts?: { includeShortcuts?: boolean }) => Promise<{ok: boolean, name?: string, error?: string}>} [exportDiagnostics]  문제 보고용 기록 묶기(R2-DIAG-1) — zip 하나로 다운로드 폴더에 저장
 * @property {() => Promise<{revision: number, snapshot: UpdateState | null} | UpdateState | null>} [getUpdateState]  이동형 업데이트 팝업 현재 상태 조회(리비전 봉투 또는 스냅숏)
 * @property {(requestId: string) => Promise<UpdateCheckFinished | null>} [getUpdateCheckResult]  수동 확인 단발 종결 결과 조회
 * @property {(level: string, message: string) => Promise<void>} [uiLog]  화면 진단 로그 기록
 * @property {() => Promise<boolean>} [whenUpdateReady]  업데이트 이벤트 구독 준비 완료 대기
 * @property {() => Promise<void>} [windowContentReady]  구독이 끝난 핀 툴바·녹화 테두리 창에 최신 내용을 요청
 * @property {() => Promise<boolean>} [whenEventsReady]  현재 창의 네이티브 이벤트 구독 등록 완료 대기
 * @property {() => Promise<{windowLabel: string, excludeRequested: boolean, excludeEffective: boolean, audioOwner: string | null, platform: string}>} [timerReady]  타이머 창 준비 완료 및 표시
 * @property {(exclude: boolean) => Promise<{requested: boolean, effective: boolean}>} [timerSetCaptureExclude]  타이머 창 캡처·녹화 제외 전환
 * @property {() => Promise<Array<{label: string, x: number, y: number, width: number, height: number, physX?: number, physY?: number, physW?: number, physH?: number}>>} [timerOtherRects]  다른 타이머 창 논리·물리 좌표
 * @property {(kind: 'tick'|'tick_check'|'end') => Promise<{allowed: boolean, owner: string | null}>} [timerClaimAudio]  다중 창 틱 소유권·동시 종료음 중복 방지
 * @property {(active: boolean) => Promise<void>} [timerSetActive]  타이머 창 활성 세션 여부 보고
 * @property {() => Promise<void>} [timerForceCloseAll]  열린 모든 타이머 창 강제 일괄 닫기
 * @property {() => Promise<VaultSnapshot>} [vaultList]  클립보드 보관함 스냅샷 조회
 * @property {(id: string, fromWidget?: boolean) => Promise<VaultCopyResult>} [vaultCopy]  보관함 항목을 OS 클립보드에 즉시 복사(선택 시 자동 붙여넣기)
 * @property {(id: string) => Promise<VaultSnapshot>} [vaultTogglePin]  항목 상단 고정(잠금) 토글
 * @property {(id: string) => Promise<VaultSnapshot>} [vaultDelete]  단일 항목 삭제
 * @property {(includePinned?: boolean) => Promise<VaultSnapshot>} [vaultClear]  보관함 비우기
 * @property {(mode: '15m'|'indefinite'|'resume') => Promise<VaultSnapshot>} [vaultPause]  시크릿 일시정지 전환
 * @property {(id: string, action: 'pinToScreen'|'openDraw'|'saveFile'|'openUrl') => Promise<void>} [vaultAction]  우클릭 슉쇽 연동
 * @property {() => Promise<void>} [vaultOpenSettings]  보관함 설정 탭 열기
 * @property {() => Promise<void>} [vaultClose]  보관함 빠른 위젯 닫기
 * @property {(active: boolean) => Promise<void>} [vaultSetBlurGuard]  컨텍스트 메뉴 열림 중 블러 숨김 가드
 * @property {(mode: 'normal'|'widget'|'maximized'|'fullscreen', opts?: { targetBounds?: { x?: number|null, y?: number|null, width: number, height: number } | null, alwaysOnTop?: boolean|null }) => Promise<{ mode: string, preExpandMode: string, x: number, y: number, width: number, height: number, alwaysOnTop: boolean }>} [timerSetWindowMode]  타이머 창 4상태 보더리스 모드 전환
 * @property {(alwaysOnTop: boolean) => Promise<boolean>} [timerSetAlwaysOnTop]  타이머 창 항상 위 고정 동기화
 * @property {(opts?: { unmaximizeRatioX?: number|null, unmaximizeRatioY?: number|null }) => Promise<void>} [timerDragStart]  타이머 창 120Hz 드래그 시작
 * @property {() => Promise<void>} [timerDragEnd]  타이머 창 드래그 종료
 * @property {(dir: string) => Promise<void>} [timerResizeStart]  타이머 창 120Hz 8방향 리사이즈 시작
 * @property {() => Promise<void>} [timerResizeEnd]  타이머 창 리사이즈 종료
 * @property {(payload: {label?: string, boxes: Array<{x: number, y: number, w: number, h: number, role: string, interactive?: boolean, splitAxis?: number | null, depth?: number, stableId?: number}>, rev?: number, scale?: number}) => Promise<void>} [reportSelfLayout]  자체 창 비식별 DOM 레이아웃 보고(v3)
 * @property {() => Promise<{ ready: boolean, degraded?: boolean, degradedReason: string | null, totalCount: number, assetBaseUrl?: string, categories?: string[], styles?: string[], packs: Array<{ kind: string, count: number, sha256?: string, compatible: boolean, reason?: string | null }> }>} [elementsStatus]
 * @property {(query: { q?: string, query?: string, category?: string, style?: string, pack?: string, onlyNoAttribution?: boolean, attributionFreeOnly?: boolean, classroomSafe?: boolean, classroomSafeOnly?: boolean, groupVariants?: boolean, offset?: number, limit?: number, recentIds?: string[], favoriteIds?: string[] }) => Promise<{ total: number, offset?: number, limit?: number, hasMore?: boolean, correctedQuery?: string | null, degradedReason?: string | null, hiddenUnsafe?: number, items: Array<Record<string, any>> }>} [elementsSearch]
 * @property {(id: string) => Promise<Record<string, any> | null>} [elementsMeta]
 * @property {(bytes: Uint8Array | ArrayBuffer, mime?: string) => Promise<{ assetRef: string, url: string }>} [elementsBlobPut]
 * @property {() => Promise<string>} [elementsNotices]
 * @property {(open: boolean) => Promise<void>} [elementsTouchIdle]
 * @property {(handler: (e: {type: 'state', state: InkState} | {type: 'vault', vault: VaultSnapshot | null} | {type: 'settingsTab', tab: string | null} | {type: 'island', island: IslandEvent} | {type: 'captureToast', toast: CaptureToastEvent | null} | {type: 'captureToastDialog', open: boolean} | {type: 'captureToastHover', inside: boolean} | {type: 'overlay', overlay: OverlaySession} | {type: 'capture', view: CaptureView} | {type: 'afterimage', afterimage: AfterimageEvent} | {type: 'zoom', zoom: LiveZoomState | null} | {type: 'draw', draw: DrawSession} | ({type: 'drawCommand'} & DrawCommand) | ({type: 'drawCaptureRequest'} & DrawCaptureRequest) | ({type: 'captureCommand'} & CaptureCommand) | {type: 'captureCommit', request: CaptureCommitRequest} | {type: 'update', update: {revision: number, snapshot: UpdateState | null} | UpdateState | null} | {type: 'updateCheckFinished', result: UpdateCheckFinished | null} | {type: 'systemPower', kind?: string} | {type: 'timerAudioOwner', owner: string | null} | {type: 'timerCloseAll', promptOwner: string | null, force?: boolean} | {type: 'timerDragEnd', bounds: {x: number, y: number, width: number, height: number} | null} | {type: 'timerResizeEnd', bounds: {x: number, y: number, width: number, height: number} | null} | {type: 'timerModeChanged', payload: {mode: string, preExpandMode: string, x: number, y: number, width: number, height: number, alwaysOnTop: boolean} | null} | {type: 'pinStyle', id: number, themeId: PinThemeId, imageFrame: PinImageFrame, layoutRev: number} | {type: 'pinImageReady', id: number, url: string, rev: number} | {type: 'pinToolbarOpen', payload: any} | {type: 'pinToolbarSync', payload: any} | {type: 'pinToolbarHide', sessionSeq?: number} | {type: 'pinToolbarCmd', sessionSeq: number, pinId: number, cmd: any} | {type: 'pinToolbarState', sessionSeq: number, pinId: number, open: boolean, mode: string, focusBorrowed: boolean, subOpen: boolean}) => void) => () => void} subscribe
 */

/**
 * 주석 층 답의 원본 바이트 본문: `[머리 길이 u32 LE][머리 JSON(UTF-8)][RGBA]`(Rust `AnnotatedCommit::decode`와 1:1).
 * base64로 바꾸지 않는다(03 §4).
 * @param {CaptureCommitMeta} meta
 * @param {Uint8Array | Uint8ClampedArray | null | undefined} rgba
 * @returns {Uint8Array}
 */
export function encodeAnnotatedCommit(meta, rgba) {
  const head = new TextEncoder().encode(JSON.stringify(meta));
  const body = rgba ?? new Uint8Array(0);
  const out = new Uint8Array(4 + head.length + body.length);
  new DataView(out.buffer).setUint32(0, head.length, true);
  out.set(head, 4);
  out.set(body, 4 + head.length);
  return out;
}

/**
 * encodeAnnotatedCommit의 반대(시험·가짜 클라이언트용).
 * @param {Uint8Array} bytes
 * @returns {{ meta: CaptureCommitMeta, rgba: Uint8Array }}
 */
export function decodeAnnotatedCommit(bytes) {
  const n = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength).getUint32(0, true);
  const meta = JSON.parse(new TextDecoder().decode(bytes.subarray(4, 4 + n)));
  return { meta, rgba: bytes.subarray(4 + n) };
}

/**
 * 판서 캡처 응답 원본 바이트 본문: `[머리 길이 u32 LE][머리 JSON(UTF-8)][RGBA]`(Rust `DrawCaptureReply::decode`와 1:1).
 * @param {DrawCaptureReplyHeader} header
 * @param {Uint8Array | Uint8ClampedArray | null | undefined} [rgba]
 * @returns {Uint8Array}
 */
export function encodeDrawCaptureReply(header, rgba) {
  const head = new TextEncoder().encode(JSON.stringify(header));
  const body = rgba ?? new Uint8Array(0);
  const out = new Uint8Array(4 + head.length + body.length);
  new DataView(out.buffer).setUint32(0, head.length, true);
  out.set(head, 4);
  out.set(body, 4 + head.length);
  return out;
}

export const SHORTCUT_GROUPS = [
  { id: 'capture', title: '캡처·녹화', scope: 'global' },
  { id: 'tools', title: '화면 도구', scope: 'global' },
  { id: 'quick', title: '빠른 동작', scope: 'global' },
  { id: 'capture-mode', title: '캡처 화면 안', scope: 'capture' },
  { id: 'draw-mode', title: '판서 화면 안', scope: 'draw' },
  { id: 'zoom-mode', title: '실시간 확대 안', scope: 'zoom' },
];

/** 키 조합을 화면용 키캡 배열로(Windows 'Shift', 맥 기호). */
export function keycaps(combo, platform = 'windows') {
  if (!combo) return [];
  const mac = { Ctrl: '⌃', Option: '⌥', Alt: '⌥', Shift: '⇧', Cmd: '⌘' };
  return combo.split('+').map((k) => (platform === 'macos' && mac[k] ? mac[k] : k));
}
