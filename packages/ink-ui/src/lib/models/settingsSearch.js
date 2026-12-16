// 설정 찾기(R2-SET-1 · v5) — 11개 메뉴·승격 4키·타이머·화질·사용 설명서 9종·단축키 통합 검색.

/**
 * @typedef {{
 *   id: string,
 *   tab: 'capture' | 'recording' | 'draw' | 'zoom' | 'pin' | 'clipboard' | 'timer' | 'storage' | 'shortcuts' | 'general' | 'help' | 'info',
 *   tabKey: string,
 *   titleKo: string,
 *   titleEn: string,
 *   matchTexts: string[],
 *   keywords: string[],
 *   platformOnly?: 'macos' | 'windows',
 * }} SettingsSearchEntry
 */

/** @type {SettingsSearchEntry[]} */
export const SETTINGS_SEARCH_ITEMS = [
  // ── 01 화면 캡처 ──
  {
    id: 'capture.result',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: 'Enter · 더블클릭 하면',
    titleEn: 'On Enter or double-click',
    matchTexts: ['Enter · 더블클릭 하면', 'On Enter or double-click'],
    keywords: ['복사', '저장', '둘 다', '클립보드', '결과', 'clipboard', 'copy', 'save', 'capture'],
  },
  {
    id: 'capture.toastDuration',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '완료 프리뷰 카드',
    titleEn: 'Completion preview card',
    matchTexts: ['완료 프리뷰 카드', 'Completion preview card'],
    keywords: ['프리뷰', '토스트', '팝업', '알림', '미리보기', '3초', '5초', '10초', '15초', '직접 닫기', '끔', 'toast', 'preview', 'popup', 'duration', 'stay'],
  },
  {
    id: 'capture.cursor',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '마우스 커서도 찍기',
    titleEn: 'Include mouse cursor',
    matchTexts: ['마우스 커서도 찍기', 'Include mouse cursor'],
    keywords: ['커서', '포인터', '화살표', 'cursor', 'pointer', 'mouse'],
  },
  {
    id: 'capture.sound',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '찰칵 소리',
    titleEn: 'Shutter sound',
    matchTexts: ['찰칵 소리', 'Shutter sound'],
    keywords: ['소리', '효과음', '무음', '셔터', '미리듣기', 'sound', 'audio', 'shutter', 'preview'],
  },
  {
    id: 'capture.delay',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '지연 촬영',
    titleEn: 'Capture delay',
    matchTexts: ['지연 촬영', 'Capture delay', '3초', '5초', '10초'],
    keywords: ['지연', '지연 캡처', '카운트다운', '타이머 캡처', '메뉴 촬영', 'delay', 'countdown', 'timer capture'],
  },
  {
    id: 'capture.quickMode',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '빠른 캡처 동작',
    titleEn: 'Quick capture mode',
    matchTexts: ['빠른 캡처 동작', 'Quick capture mode', '빠른 캡처', 'Quick capture', '눌렀을 때', 'When pressing'],
    keywords: ['Ctrl+F1', 'F2', '빠른 캡처', '화면 전체', '전체 화면', '활성 창', '창 고르기', '즉시 캡처', 'quick capture', 'screen', 'active window'],
  },
  {
    id: 'capture.quickResult',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '완료 후 동작',
    titleEn: 'After capture',
    matchTexts: ['완료 후 동작', 'After capture'],
    keywords: ['Ctrl+F1', 'F2', '빠른 캡처', '복사만', '저장만', '복사+저장', 'quick capture', 'copy', 'save', 'both'],
  },
  {
    id: 'capture.quickFolder',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '빠른 캡처 저장 위치',
    titleEn: 'Quick capture save folder',
    matchTexts: ['빠른 캡처 저장 위치', 'Quick capture save folder'],
    keywords: ['Ctrl+F1', 'F2', '빠른 캡처', '저장 위치', '전용 폴더', '경로', '폴더', '기본값', 'quick folder', 'path', 'save location'],
  },
  {
    id: 'capture.outputCustom',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '이미지 파일 저장 시 (영역 캡처)',
    titleEn: 'When saving image files (region capture)',
    matchTexts: ['이미지 파일 저장 시', 'When saving image files'],
    keywords: ['F1', '영역 캡처', '직접 설정', '화질', '형식', '해상도', 'jpg', 'webp', 'png', 'region', 'custom', 'quality', 'format'],
  },
  {
    id: 'capture.quickOutputCustom',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '이미지 파일 저장 시 (빠른 캡처)',
    titleEn: 'When saving image files (quick capture)',
    matchTexts: ['이미지 파일 저장 시', 'When saving image files'],
    keywords: ['Ctrl+F1', 'F2', '빠른 캡처', '직접 설정', '화질', '형식', '해상도', 'jpg', 'webp', 'png', 'quick', 'custom', 'quality', 'format'],
  },
  {
    id: 'capture.fixedWidth',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '고정 영역 크기',
    titleEn: 'Fixed region size',
    matchTexts: ['고정 영역', '고정 영역 크기', 'Fixed region', 'Fixed region size'],
    keywords: ['고정', '크기', '너비', '높이', '픽셀', '해상도', 'fixed', 'width', 'height', 'pixel', 'size'],
  },
  {
    id: 'capture.element',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '세부 영역까지 찾기',
    titleEn: 'Detect inner elements',
    matchTexts: ['세부 영역까지 찾기', 'Detect inner elements', 'UI 요소까지 찾기', 'Detect UI elements'],
    keywords: ['세부 영역', '스마트 인식', '자동 인식', '요소', '버튼', '표', '창 단위', 'element', 'detect', 'smart', 'inner'],
  },
  {
    id: 'capture.magnet',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '자동 맞춤',
    titleEn: 'Snap to edges',
    matchTexts: ['모서리 자석', '자동 맞춤', 'Snap to edges'],
    keywords: ['모서리 자석', '자석', '맞춤', '스냅', '경계', 'magnet', 'snap', 'edges'],
  },
  {
    id: 'capture.excluded',
    tab: 'capture',
    tabKey: 'settings.tab.capture',
    titleKo: '찾지 않을 앱',
    titleEn: 'Excluded apps',
    matchTexts: ['찾지 않을 앱', 'Excluded apps'],
    keywords: ['제외', '예외', '느림', 'exe', '앱', 'exclude', 'ignore', 'app'],
  },

  // ── 02 화면 녹화 ──
  {
    id: 'record.quality',
    tab: 'recording',
    tabKey: 'settings.tab.recording',
    titleKo: '녹화 화질',
    titleEn: 'Recording quality',
    matchTexts: ['녹화 화질', 'Recording quality', '선명하게', '보통 (권장)', '용량 줄이기'],
    keywords: ['녹화 화질', '비트레이트', '용량', '영상 화질', 'mb/분', 'record quality', 'bitrate', 'high', 'standard', 'compact'],
  },
  {
    id: 'record.maxResolution',
    tab: 'recording',
    tabKey: 'settings.tab.recording',
    titleKo: '최대 녹화 해상도',
    titleEn: 'Max recording resolution',
    matchTexts: ['최대 녹화 해상도', 'Max recording resolution', '원본', '1080p', '720p'],
    keywords: ['녹화 해상도', '1080p', '720p', '4k', '축소', '용량', 'max resolution', 'scale', 'hd', 'fhd'],
  },
  {
    id: 'record.fps',
    tab: 'recording',
    tabKey: 'settings.tab.recording',
    titleKo: '부드러움 (FPS)',
    titleEn: 'Recording frame rate (FPS)',
    matchTexts: ['부드러움', 'Frame rate', 'Smoothness', '녹화 부드러움'],
    keywords: ['녹화', '프레임', '30 fps', '60 fps', '영상', 'record', 'fps', 'video', 'frame rate'],
  },
  {
    id: 'record.cursor',
    tab: 'recording',
    tabKey: 'settings.tab.recording',
    titleKo: '마우스 커서도 녹화',
    titleEn: 'Show cursor in recording',
    matchTexts: ['마우스 커서도 녹화', 'Show cursor in recording'],
    keywords: ['녹화 커서', '마우스', '화살표', '영상 커서', 'record cursor', 'pointer'],
  },
  {
    id: 'record.mic',
    tab: 'recording',
    tabKey: 'settings.tab.recording',
    titleKo: '마이크 소리',
    titleEn: 'Microphone',
    matchTexts: ['마이크 소리', 'Microphone'],
    keywords: ['녹화', '음성', '소리', '장치', 'mic', 'microphone', 'audio', 'voice'],
  },

  // ── 03 그리기·칠판 ──
  {
    id: 'draw.color',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '처음 색',
    titleEn: 'Default color',
    matchTexts: ['처음 색', 'Default color'],
    keywords: ['판서', '그리기', '펜 색', '빨강', '노랑', '파랑', '흰색', '검정', '8색', 'color', 'pen', 'draw'],
  },
  {
    id: 'draw.width',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '굵기',
    titleEn: 'Stroke width',
    matchTexts: ['굵기', 'Stroke width'],
    keywords: ['판서', '그리기', '두께', '선', '슬라이더', 'width', 'thickness', 'stroke', 'size'],
  },
  {
    id: 'draw.smoothing',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '떨림 보정',
    titleEn: 'Stroke smoothing',
    matchTexts: ['떨림 보정', 'Line smoothing', 'Stroke smoothing'],
    keywords: ['판서', '그리기', '손떨림', '부드럽게', '보정', 'smooth', 'stabilize'],
  },
  {
    id: 'draw.straighten',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '거의 곧은 선은 곧게',
    titleEn: 'Straighten near-lines',
    matchTexts: ['거의 곧은 선은 곧게', 'Straighten near-lines', 'Straighten near-straight lines'],
    keywords: ['직선', '수평', '수직', '판서', '그리기', 'straight', 'line'],
  },
  {
    id: 'draw.shapeOnHold',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '멈추면 도형으로',
    titleEn: 'Hold to snap shape',
    matchTexts: ['멈추면 도형으로', 'Hold to snap shape', '도형 보정', 'Snap to shape on hold'],
    keywords: ['도형', '원', '사각형', '화살표', '보정', '판서', '그리기', 'shape', 'auto'],
  },
  {
    id: 'draw.shapeApply',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '도형 바꾸는 방식',
    titleEn: 'Shape snap mode',
    matchTexts: ['도형 바꾸는 방식', 'Shape snap mode'],
    keywords: ['도형', '바꾸는 방식', '묻고 바꾸기', '바로 바꾸기', 'shape', 'suggest', 'auto'],
  },
  {
    id: 'draw.startZoom',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '그리기 시작 배율',
    titleEn: 'Initial draw zoom',
    matchTexts: ['처음 확대 크기', '그리기 시작 배율', 'Initial zoom in draw mode'],
    keywords: ['판서 확대', '휠 확대', '배율', '그리기 배율', 'draw zoom', 'startZoom', '1.75'],
  },
  {
    id: 'draw.keep',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '나갈 때 보관',
    titleEn: 'Keep on exit',
    matchTexts: ['나갈 때 보관', 'Keep on exit', 'Keep drawing on exit'],
    keywords: ['판서', '그리기', '보관', '복원', '다시 열기', 'keep', 'restore'],
  },
  {
    id: 'draw.esc',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: 'Esc 키',
    titleEn: 'Esc key',
    matchTexts: ['Esc 키', 'Esc key', 'Esc key behavior'],
    keywords: ['판서', '그리기', '나가기', '한 단계씩', 'esc', 'exit'],
  },
  {
    id: 'draw.rightClickPan',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '확대 중 오른쪽 클릭',
    titleEn: 'Right-click while zoomed',
    matchTexts: ['확대 중 오른쪽 클릭', 'Right-click while zoomed'],
    keywords: ['손 모드', '이동', '판서', '그리기', '우클릭', 'pan', 'right click'],
  },
  {
    id: 'board.defaultTemplate',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '기본 칠판',
    titleEn: 'Default board',
    matchTexts: ['기본 칠판', '칠판 템플릿', 'Default board', 'Board templates', '화이트보드', '초록 칠판', '블랙 슬레이트', '모눈 노트', '줄 노트', '블루프린트'],
    keywords: ['칠판', '템플릿', '화이트보드', '초록 칠판', '원목 칠판', '검정 보드', '아이보리 도트', '모눈', '줄 노트', '네이비 도트', '블루프린트', 'whiteboard', 'chalkboard', 'blackboard', 'grid', 'ruled', 'blueprint', 'board', 'template'],
  },
  {
    id: 'board.autoInkColor',
    tab: 'draw',
    tabKey: 'settings.tab.draw',
    titleKo: '칠판에 맞는 펜 색 자동 추천',
    titleEn: 'Auto-pick readable ink color',
    matchTexts: ['칠판에 맞는 펜 색 자동 추천', 'Auto-pick readable ink color'],
    keywords: ['칠판', '자동', '펜 색', '형광펜', '대비', '잘 보이는 색', 'auto', 'ink', 'contrast', 'color', 'board'],
  },

  // ── 04 화면 확대 ──
  {
    id: 'zoom.startScale',
    tab: 'zoom',
    tabKey: 'settings.tab.zoom',
    titleKo: '처음 확대 크기',
    titleEn: 'Initial zoom scale',
    matchTexts: ['처음 확대 크기', 'Initial zoom scale', 'Initial live zoom scale', '실시간 확대', '시작 배율'],
    keywords: ['실시간 확대', '확대', '휠', '배율', '처음 확대', 'zoom', 'wheel', 'scale', 'initial', '1.2'],
  },
  {
    id: 'zoom.cursorStyle',
    tab: 'zoom',
    tabKey: 'settings.tab.zoom',
    titleKo: '커서 모양',
    titleEn: 'Cursor style',
    matchTexts: ['커서 모양', 'Cursor style', '확대 커서', 'Zoom cursor'],
    keywords: ['실시간 확대', '확대', '커서', '포인터', '후광', '꺾쇠', '링', '잉크 점', '배율 칩', '펄스', 'zoom', 'cursor', 'brackets', 'ring', 'drop', 'pill', 'pulse', 'halo'],
  },
  {
    id: 'zoom.minimap',
    tab: 'zoom',
    tabKey: 'settings.tab.zoom',
    titleKo: '위치 지도 보이기',
    titleEn: 'Show minimap',
    matchTexts: ['위치 지도 보이기', 'Show minimap'],
    keywords: ['실시간 확대', '확대', '미니맵', '지도', 'minimap', 'zoom', 'map'],
  },
  {
    id: 'zoom.shareCompat',
    tab: 'zoom',
    tabKey: 'settings.tab.zoom',
    titleKo: '화면 공유 호환 모드',
    titleEn: 'Screen-share compatibility',
    matchTexts: ['화면 공유 호환 모드', 'Screen-share compatibility'],
    keywords: ['실시간 확대', '화면 공유', '줌', '팀즈', '디스코드', '호환', '맥', 'zoom', 'discord', 'mac', 'share', 'compat'],
  },
  {
    id: 'zoom.crispText',
    tab: 'zoom',
    tabKey: 'settings.tab.zoom',
    titleKo: '텍스트 선명도 보정',
    titleEn: 'Text sharpness boost',
    matchTexts: ['텍스트 선명도 보정', 'Text sharpness boost', '선명', '표준'],
    keywords: ['선명', '화질', '글자', '텍스트', '흐림', '보정', '표준', '샤프닝', 'sharp', 'crisp', 'quality', 'blur', 'text', 'shader'],
  },

  // ── 05 클립보드 붙이기 ──
  {
    id: 'general.pin',
    tab: 'pin',
    tabKey: 'settings.tab.pin',
    titleKo: '클립보드 붙이기 테마',
    titleEn: 'Clipboard pin themes',
    matchTexts: ['클립보드 붙이기', 'Paste clipboard', '디자인 적용', '이미지 프레임', 'Theme mode', 'Card themes', 'Image frame'],
    keywords: ['클립보드', '붙이기', '노트', '디자인', '테마', '혼합', '프로스티드', '옵시디언', '버터', '미스트', '스튜디오', '세이지', '라벤더', '프레임', 'paste', 'clipboard', 'note', 'design', 'card', 'theme', 'mix', 'shuffle', 'frame', 'pin'],
  },
  {
    id: 'general.topmost',
    tab: 'pin',
    tabKey: 'settings.tab.pin',
    titleKo: '창을 맨 위에',
    titleEn: 'Keep on top',
    matchTexts: ['고정한 창 테두리', 'Pinned window border', '고정한 창', 'Pinned windows'],
    keywords: ['창 항상 위', '창을 맨 위에', '핀', '고정', '테두리', '소리', 'topmost', 'always on top', 'pin', 'border'],
    platformOnly: 'windows',
  },

  // ── 06 타이머 ──
  {
    id: 'timer.defaultFace',
    tab: 'timer',
    tabKey: 'settings.tab.timer',
    titleKo: '기본 시계 디자인',
    titleEn: 'Default clock face',
    matchTexts: ['기본 시계 디자인', 'Default clock face', '어퍼처', '스플릿 플립', '버니어', '스위스'],
    keywords: ['타이머', '시계', '페이스', '어퍼처', '플립', '버니어', '스위스', 'timer', 'clock', 'face', 'aperture', 'flip', 'vernier', 'swiss'],
  },
  {
    id: 'timer.defaultDurationSec',
    tab: 'timer',
    tabKey: 'settings.tab.timer',
    titleKo: '기본 시간',
    titleEn: 'Default duration',
    matchTexts: ['기본 시간', 'Default duration', '1분', '3분', '5분', '10분', '15분', '30분'],
    keywords: ['타이머 시간', '분', '초', '초기 시간', 'countdown', 'duration', 'timer minutes'],
  },
  {
    id: 'timer.fontId',
    tab: 'timer',
    tabKey: 'settings.tab.timer',
    titleKo: '타이머 숫자 글꼴',
    titleEn: 'Timer numeral font',
    matchTexts: ['숫자 글꼴', 'Numeral font'],
    keywords: ['타이머 글꼴', '폰트', 'mono', 'paperlogy', 'freesentation', 'font', 'timer font'],
  },
  {
    id: 'timer.volume',
    tab: 'timer',
    tabKey: 'settings.tab.timer',
    titleKo: '타이머 음량 · 음소거',
    titleEn: 'Timer volume & mute',
    matchTexts: ['음량', '전체 음소거', 'Volume', 'Mute all'],
    keywords: ['타이머 소리', '음소거', '볼륨', '무음', 'volume', 'mute', 'timer audio'],
  },
  {
    id: 'timer.tickSound',
    tab: 'timer',
    tabKey: 'settings.tab.timer',
    titleKo: '초당 틱 · 예고 · 종료 알림음',
    titleEn: 'Tick, warning & end chimes',
    matchTexts: ['틱 음원', '종료 예고 알림', '종료 음원', 'Tick sound', 'Warning alert', 'Completion sound'],
    keywords: ['알림음', '초침', '예고', '종료음', '종', '차임', 'bell', 'chime', 'warning', 'tick', 'sound'],
  },
  {
    id: 'timer.excludeFromCapture',
    tab: 'timer',
    tabKey: 'settings.tab.timer',
    titleKo: '캡처 · 녹화에서 타이머 숨기기',
    titleEn: 'Hide timer from capture & recording',
    matchTexts: ['캡처 · 녹화에서 숨기기', 'Hide from capture & recording'],
    keywords: ['타이머 숨기기', '캡처 제외', '화면 공유 보호', 'exclude', 'hide timer'],
  },

  // ── 07 클립보드 보관함 ──
  {
    id: 'clipboard.enabled',
    tab: 'clipboard',
    tabKey: 'settings.tab.clipboard',
    titleKo: '백그라운드 자동 보관',
    titleEn: 'Auto-save clipboard',
    matchTexts: ['백그라운드 자동 보관', 'Auto-save clipboard'],
    keywords: ['클립보드', '보관함', '히스토리', '복사 기록', '자동 보관', '감시', 'clipboard', 'vault', 'history', 'capture', 'auto save'],
  },
  {
    id: 'clipboard.maxItems',
    tab: 'clipboard',
    tabKey: 'settings.tab.clipboard',
    titleKo: '최대 보관 개수',
    titleEn: 'Max stored items',
    matchTexts: ['최대 보관 개수', 'Max stored items'],
    keywords: ['보관함', '개수', '상한', '최대', '스냅샷', '5개', '10개', '20개', '30개', '50개', '상단 고정 제외', '비잠금', '최근 미사용', 'clipboard', 'vault', 'limit', 'items', 'count'],
  },
  {
    id: 'clipboard.retention',
    tab: 'clipboard',
    tabKey: 'settings.tab.clipboard',
    titleKo: '보관 수명',
    titleEn: 'Retention',
    matchTexts: ['보관 수명', 'Retention', '종료 시 비우기', '직접 비우기'],
    keywords: ['보관함', '수명', '기간', '자동 비우기', '종료', '24시간', '7일', '유지', '업데이트', '최근 사용', '최근 미사용', 'clipboard', 'vault', 'retention', 'session', 'expire'],
  },
  {
    id: 'clipboard.autoPaste',
    tab: 'clipboard',
    tabKey: 'settings.tab.clipboard',
    titleKo: '항목 클릭 시 자동 붙여넣기',
    titleEn: 'Auto-paste on click',
    matchTexts: ['항목 클릭 시 자동 붙여넣기', 'Auto-paste on click'],
    keywords: ['보관함', '자동 붙여넣기', '붙여넣기', '복원', '클릭', '위젯', 'auto paste', 'paste', 'restore', 'clipboard', 'vault'],
  },
  {
    id: 'clipboard.ignoreConcealed',
    tab: 'clipboard',
    tabKey: 'settings.tab.clipboard',
    titleKo: '민감·비밀 클립보드 저장 안 함',
    titleEn: 'Ignore sensitive clipboards',
    matchTexts: ['민감·비밀 클립보드 저장 안 함', 'Ignore sensitive clipboards'],
    keywords: ['보관함', '비밀번호', '암호', '민감', '프라이버시', '보안', '패스워드', 'password', 'concealed', 'secret', 'privacy', 'ignore'],
  },
  {
    id: 'clipboard.excludedApps',
    tab: 'clipboard',
    tabKey: 'settings.tab.clipboard',
    titleKo: '제외 앱 목록',
    titleEn: 'Excluded apps',
    matchTexts: ['제외 앱 목록', 'Excluded apps'],
    keywords: ['보관함', '제외 앱', '차단 앱', '패스워드 매니저', '무시', 'clipboard', 'vault', 'excluded', 'ignore', 'apps'],
  },
  {
    id: 'clipboard.clearOsOnPurge',
    tab: 'clipboard',
    tabKey: 'settings.tab.clipboard',
    titleKo: '비울 때 시스템 클립보드도 초기화',
    titleEn: 'Also clear OS clipboard on purge',
    matchTexts: ['비울 때 시스템 클립보드도 초기화', 'Also clear OS clipboard on purge'],
    keywords: ['보관함', '비우기', '초기화', '시스템 클립보드', '완전 삭제', 'clear', 'purge', 'wipe', 'clipboard', 'vault'],
  },

  // ── 08 파일·저장 ──
  {
    id: 'output.folder',
    tab: 'storage',
    tabKey: 'settings.tab.storage',
    titleKo: '저장 폴더',
    titleEn: 'Save folder',
    matchTexts: ['저장 폴더', 'Save folder'],
    keywords: ['경로', '폴더', '바꾸기', '열기', '사진', 'folder', 'output', 'directory', 'save'],
  },
  {
    id: 'output.dateSubfolder',
    tab: 'storage',
    tabKey: 'settings.tab.storage',
    titleKo: '날짜별 폴더에 정리',
    titleEn: 'Organize in date folders',
    matchTexts: ['날짜별 폴더에 정리', 'Organize in date folders'],
    keywords: ['날짜', '하위 폴더', '자동 정리', 'yyyy-mm-dd', 'date', 'subfolder', 'organize'],
  },
  {
    id: 'output.template',
    tab: 'storage',
    tabKey: 'settings.tab.storage',
    titleKo: '파일 이름 형식 · 규칙',
    titleEn: 'File name format & pattern',
    matchTexts: ['파일 이름', '파일 이름 형식', '앞말', 'File name', 'File naming style', 'Filename format'],
    keywords: ['이름 규칙', '날짜', '번호', '앞말', '접두사', '프리셋', '단순', '토큰', '템플릿', 'filename', 'template', 'naming', 'prefix', 'preset', 'tokens'],
  },
  {
    id: 'output.format',
    tab: 'storage',
    tabKey: 'settings.tab.storage',
    titleKo: '이미지 파일 형식',
    titleEn: 'Image file format',
    matchTexts: ['이미지 파일 형식', 'Image file format', 'PNG', 'JPG', 'WebP'],
    keywords: ['포맷', '형식', 'png', 'jpg', 'jpeg', 'webp', '확장자', '용량', '투명', 'format', 'extension', 'transparency'],
  },
  {
    id: 'output.quality',
    tab: 'storage',
    tabKey: 'settings.tab.storage',
    titleKo: '이미지 저장 화질',
    titleEn: 'Image save quality',
    matchTexts: ['이미지 저장 화질', 'Image save quality', '선명하게', '균형', '가볍게'],
    keywords: ['화질', '압축', '선명', '균형', '가볍게', '용량', '무손실', 'quality', 'sharp', 'balanced', 'compact', 'compression'],
  },
  {
    id: 'output.scaleMode',
    tab: 'storage',
    tabKey: 'settings.tab.storage',
    titleKo: '저장 해상도',
    titleEn: 'Export resolution',
    matchTexts: ['저장 해상도', 'Export resolution', '원본 크기', '화면 크기 (1×)', '50%', '긴 변 1920px', '1920 px max', 'Original size', 'Native size'],
    keywords: ['고해상도', '레티나', '배율', '크기', '해상도', '축소', '절반', '1x', '50', '1920', 'hidpi', 'retina', 'dpi', 'scale', 'resolution', 'half', 'native', 'logical'],
  },
  {
    id: 'capture.historyMax',
    tab: 'storage',
    tabKey: 'settings.tab.storage',
    titleKo: '최근 캡처 영역 기록 · 지우기',
    titleEn: 'Saved capture areas & clear',
    matchTexts: ['캡처 기록', '기록 보관 개수', '최근 캡처 영역 기록', '영역 기록 보관 개수', 'Capture history', 'Max kept captures', 'Saved capture areas'],
    keywords: ['최근', '방금', '직전', '지우기', '기록', '영역', '좌표', 'history', 'recent', 'area', 'coordinates', 'clear', 'historyMax'],
  },

  // ── 09 일반 ──
  {
    id: 'general.checkup',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '권한 점검',
    titleEn: 'Permission check',
    matchTexts: ['권한 점검', 'Permission check', '화면 기록', '손쉬운 사용'],
    keywords: ['권한', '화면 기록', '손쉬운 사용', '점검', '다시 시작', 'permission', 'screen recording', 'accessibility', 'checkup', 'mac'],
    platformOnly: 'macos',
  },
  {
    id: 'general.checkup',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '단축키·시작 점검',
    titleEn: 'Shortcuts & startup check',
    matchTexts: ['단축키·시작 점검', 'Shortcuts & startup check', '단축키 겹침', '시작 프로그램에 등록 여부'],
    keywords: ['점검', '단축키 겹침', '단축키 충돌', '다른 앱', '시작 프로그램', 'conflict', 'checkup', 'startup'],
    platformOnly: 'windows',
  },
  {
    id: 'general.theme',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '테마',
    titleEn: 'Theme',
    matchTexts: ['테마', 'Theme'],
    keywords: ['모양', '밝게', '어둡게', '기기 설정', '라이트', '다크', '시스템 따라', 'theme', 'light', 'dark', 'system', 'appearance'],
  },
  {
    id: 'general.textScale',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '글자 크기',
    titleEn: 'Text size',
    matchTexts: ['글자 크기', 'Text size', '보통 (14px)', '크게 (+2px)'],
    keywords: ['글씨', '폰트 크기', '크게', '작게', '가독성', '확대', '+2px', 'text scale', 'font size', 'larger'],
  },
  {
    id: 'general.lang',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '언어',
    titleEn: 'Language',
    matchTexts: ['언어', 'Language'],
    keywords: ['한국어', '영어', '다국어', 'language', 'english', 'korean', 'locale'],
  },
  {
    id: 'general.autostart',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '시작 프로그램에 등록',
    titleEn: 'Launch at sign-in',
    matchTexts: ['시작 프로그램에 등록', 'Launch at sign-in'],
    keywords: ['시작', '시작 프로그램', '로그인하면 실행', '자동 실행', '부팅', '켤 때 같이 켜기', '메뉴 막대', '작업 표시줄', '트레이', 'autostart', 'startup', 'login', 'tray'],
  },
  {
    id: 'general.firstRun',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '시작 마법사 다시 열기',
    titleEn: 'Reopen Setup Wizard',
    matchTexts: ['시작 마법사 다시 열기', 'Reopen Setup Wizard', '첫 실행 안내', 'First-run guide'],
    keywords: ['시작 마법사', '처음', '카드', '온보딩', '초기 설정', '다시 보기', '다시 열기', 'wizard', 'onboarding', 'first run', 'setup', 'welcome'],
  },
  {
    id: 'update.auto',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '자동으로 새 판 확인',
    titleEn: 'Check for updates automatically',
    matchTexts: ['자동으로 새 판 확인', 'Check for updates automatically'],
    keywords: ['업데이트', '자동 업데이트', '새 판', '버전', '확인', 'update', 'auto', 'check', 'version'],
  },
  {
    id: 'update.check',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '업데이트 지금 확인',
    titleEn: 'Check for updates now',
    matchTexts: ['지금 판', 'Current version', '지금 확인', 'Check now'],
    keywords: ['업데이트', '지금 확인', '지금 판', '새 버전', 'update', 'check now', 'version'],
  },
  {
    id: 'general.location',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '설정 위치',
    titleEn: 'Settings file',
    matchTexts: ['설정 위치', 'Settings file'],
    keywords: ['설정 파일', '폴더', 'finder', '탐색기', '경로', '포터블', 'location', 'settings.json', 'reveal', 'folder'],
  },
  {
    id: 'general.transfer',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '설정 옮기기',
    titleEn: 'Transfer settings',
    matchTexts: ['설정 옮기기', 'Transfer settings'],
    keywords: ['내보내기', '가져오기', '백업', 'export', 'import', 'backup', 'transfer'],
  },
  {
    id: 'general.logs',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '로그 · 문제 보고용 묶기',
    titleEn: 'Logs & diagnostics',
    matchTexts: ['로그', 'Logs', '문제 보고용 기록 묶기'],
    keywords: ['기록', '오류', '폴더 열기', '7일', 'zip', 'logs', 'diagnostics', 'debug'],
  },
  {
    id: 'general.reset',
    tab: 'general',
    tabKey: 'settings.tab.general',
    titleKo: '모두 처음으로',
    titleEn: 'Reset all settings',
    matchTexts: ['모두 처음으로', 'Reset all settings'],
    keywords: ['초기화', '기본값', '되돌리기', '리셋', 'reset', 'default', 'restore'],
  },
  {
    id: 'telemetry.enabled',
    tab: 'info',
    tabKey: 'settings.tab.info',
    titleKo: '앱 품질 개선 참여 (익명)',
    titleEn: 'Help improve Shookshok (anonymous)',
    matchTexts: [
      '개인정보 보호 · 앱 개선',
      'Privacy & app improvement',
      '앱 품질 개선 참여 (익명)',
      'Help improve Shookshok (anonymous)',
      '익명 사용 통계 보내기',
      'Send anonymous usage statistics',
    ],
    keywords: ['통계', '텔레메트리', '익명', '개인정보', '전송', '사용 통계', '품질 개선', 'telemetry', 'analytics', 'usage', 'privacy', 'anonymous', 'improve', 'opt-out'],
  },

  // ── 10 사용 설명서 9종 + 문제 해결 ──
  {
    id: 'help:capture',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 찍기 3종',
    titleEn: 'User guide · Three capture modes',
    matchTexts: ['찍기 3종', 'Three capture modes'],
    keywords: ['사용 설명서', '가이드', '도움말', '찍기', '캡처', 'help', 'guide', 'capture'],
  },
  {
    id: 'help:markup',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 찍은 뒤 표시·복사',
    titleEn: 'User guide · Markup & copy',
    matchTexts: ['찍은 뒤 표시·붙이기·복사', 'Markup, paste, and copy'],
    keywords: ['사용 설명서', '모자이크', '화살표', '번호', '표시', 'markup', 'mosaic', 'annotate'],
  },
  {
    id: 'help:record',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 화면 녹화',
    titleEn: 'User guide · Screen recording',
    matchTexts: ['화면 녹화', 'Screen recording'],
    keywords: ['사용 설명서', '녹화', '동영상', '영상', 'record', 'video'],
  },
  {
    id: 'help:draw',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 화면에 그리기',
    titleEn: 'User guide · Draw on screen',
    matchTexts: ['화면에 그리기', 'Draw on screen'],
    keywords: ['사용 설명서', '판서', '그리기', '도움말', 'help', 'draw'],
  },
  {
    id: 'help:board',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 칠판 10종',
    titleEn: 'User guide · Whiteboards',
    matchTexts: ['칠판', 'Whiteboard'],
    keywords: ['사용 설명서', '화이트보드', '칠판', '판서', 'whiteboard', 'board'],
  },
  {
    id: 'help:zoom',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 화면 확대',
    titleEn: 'User guide · Zoom',
    matchTexts: ['화면 확대', 'Zoom'],
    keywords: ['사용 설명서', '확대', '돋보기', '줌', 'zoom', 'magnify'],
  },
  {
    id: 'help:pin',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 클립보드 붙이기',
    titleEn: 'User guide · Clipboard Pin',
    matchTexts: ['클립보드 붙이기', 'Clipboard Pin'],
    keywords: ['사용 설명서', '붙이기', '고정', '스티커', 'pin', 'clipboard'],
  },
  {
    id: 'help:timer',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 수업 타이머 4종',
    titleEn: 'User guide · Studio Timers',
    matchTexts: ['수업 타이머 4종', '4 Studio Timers'],
    keywords: ['사용 설명서', '타이머', '시계', '수업', 'timer', 'countdown'],
  },
  {
    id: 'help:shortcuts',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 단축키 다루기',
    titleEn: 'User guide · Shortcuts',
    matchTexts: ['단축키 다루기', 'Shortcuts'],
    keywords: ['사용 설명서', '단축키', 'fn', 'cheat sheet', 'shortcuts', 'help'],
  },
  {
    id: 'help:troubleshoot',
    tab: 'help',
    tabKey: 'settings.tab.help',
    titleKo: '사용 설명서 · 문제 해결',
    titleEn: 'User guide · Troubleshooting',
    matchTexts: ['문제 해결', 'Troubleshooting'],
    keywords: ['문제 해결', '권한', '겹침', '안 됨', '오류', 'troubleshoot', 'fix', 'help'],
  },

  // ── 11 정보 ──
  {
    id: 'info.about',
    tab: 'info',
    tabKey: 'settings.tab.info',
    titleKo: '정보 · 버전 · 오픈소스 고지',
    titleEn: 'About · Version · Open-source',
    matchTexts: ['버전', 'Version', '오픈소스', 'Open-source notices', '글꼴', 'Fonts', 'Lucide', 'Lucide Icons'],
    keywords: ['정보', '버전', '만든 이', '찰떡쌤', '스파크쌤', '라이선스', '오픈소스', '글꼴', '아이콘', 'pdf-lib', 'freesentation', 'paperlogy', 'sil ofl', '개인정보', '외부 전송', 'about', 'version', 'license', 'credits', 'opensource', 'fonts'],
  },
];

function normalizeText(v) {
  return String(v ?? '').toLowerCase().trim();
}

/**
 * 한 항목이 토큰 목록에 얼마나 잘 맞는지 점수를 계산한다(0 = 맞지 않음).
 * @param {string} title
 * @param {string[]} haystackItems
 * @param {string[]} tokens
 * @returns {number}
 */
function scoreEntry(title, haystackItems, tokens) {
  const normTitle = normalizeText(title);
  const combined = haystackItems.map(normalizeText).filter(Boolean);
  let total = 0;

  for (const token of tokens) {
    if (normTitle === token) {
      total += 120;
    } else if (normTitle.startsWith(token)) {
      total += 90;
    } else if (normTitle.includes(token)) {
      total += 60;
    } else {
      const kwMatch = combined.find((item) => item === token || item.startsWith(token) || item.includes(token));
      if (!kwMatch) return 0;
      total += kwMatch === token ? 50 : kwMatch.startsWith(token) ? 35 : 20;
    }
  }
  return total;
}

/**
 * 설정 창 검색 결과 목록을 계산한다(R2-SET-1 · v5).
 * @param {string} query
 * @param {{
 *   lang?: string,
 *   platform?: 'windows' | 'macos' | string,
 *   shortcuts?: Array<{ id: string, label: string, combo?: string, scope?: string }>,
 *   translate?: (key: string) => string,
 *   limit?: number,
 * }} [opts]
 */
export function searchSettings(query, opts = {}) {
  const clean = normalizeText(query);
  if (!clean) return [];
  const tokens = clean.split(/\s+/).filter(Boolean);
  if (tokens.length === 0) return [];

  const lang = String(opts.lang ?? 'ko').toLowerCase().startsWith('en') ? 'en' : 'ko';
  const platform = opts.platform === 'macos' ? 'macos' : 'windows';
  const tr = typeof opts.translate === 'function' ? opts.translate : (k) => k;
  const limit = Number(opts.limit ?? 8);

  const results = [];

  for (const item of SETTINGS_SEARCH_ITEMS) {
    if (item.platformOnly && item.platformOnly !== platform) continue;
    const title = lang === 'en' ? item.titleEn : item.titleKo;
    const tabLabel = tr(item.tabKey);
    const haystack = [item.titleKo, item.titleEn, tabLabel, ...item.matchTexts, ...item.keywords];
    const score = scoreEntry(title, haystack, tokens);
    if (score > 0) {
      results.push({
        id: item.id,
        tab: item.tab,
        tabLabel: tabLabel === item.tabKey ? item.tab : tabLabel,
        title,
        matchTexts: item.matchTexts,
        combo: '',
        score,
      });
    }
  }

  for (const row of opts.shortcuts ?? []) {
    if (!row?.id || !row?.label) continue;
    const tabLabel = tr('settings.tab.shortcuts');
    const haystack = [row.label, row.id, row.combo ?? '', '단축키', 'shortcut', 'key'];
    const score = scoreEntry(row.label, haystack, tokens);
    if (score > 0) {
      results.push({
        id: `shortcut:${row.id}`,
        tab: 'shortcuts',
        tabLabel: tabLabel === 'settings.tab.shortcuts' ? (lang === 'en' ? 'Shortcuts' : '단축키') : tabLabel,
        title: row.label,
        matchTexts: [row.label],
        combo: row.combo ?? '',
        scope: row.scope ?? 'global',
        score,
      });
    }
  }

  results.sort((a, b) => b.score - a.score || a.title.localeCompare(b.title));
  return results.slice(0, Math.max(1, limit));
}
