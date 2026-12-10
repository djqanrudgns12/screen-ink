import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  extractStructuredNotesFromMarkdown,
  lintReleaseNotesMarkdown,
  splitLegacyLineToItem,
} from './release-notes-spec.mjs';

const VALID_V1_MD = `# 슉쇽 2.1.0 릴리스 노트

## 1. 업데이트 알림 요약

| 순서 | 분류 | 제목 | 한 줄 설명 | 글자 수 |
|---|---|---|---|---:|
| **노트 1** | \`feature\` | \`클립보드 보관함\` | \`최근 복사한 글과 그림을 한곳에서 바로 다시 써요\` | 7 / 27자 |
| **노트 2** | \`feature\` | \`요소 라이브러리\` | \`캡처와 판서에 도형과 아이콘을 검색해 넣어요\` | 7 / 25자 |
| **노트 3** | \`polish\` | \`테두리 없는 타이머\` | \`크기를 자유롭게 바꾸고 화면에 띄워 둬요\` | 9 / 23자 |
| **노트 4** | \`speed\` | \`캡처 응답 개선\` | \`큰 모니터에서 영역 확정 지연을 줄였어요\` | 8 / 22자 |
| **노트 5** | \`fix\` | \`녹화 저장 안정화\` | \`연속 녹화 뒤 파일이 비어 있던 문제를 고쳤어요\` | 9 / 26자 |

## 2. 릴리스 노트

### 바뀐 점 (2.0.5 -> 2.1.0)
- **클립보드 보관함**: 설명
- **요소 라이브러리**: 설명
- **테두리 없는 타이머**: 설명
- **캡처 응답 개선**: 설명
- **녹화 저장 안정화**: 설명
`;

test('표준 4열 릴리스 노트를 파싱하고 AI-Slop 린트를 통과한다', () => {
  const lint = lintReleaseNotesMarkdown(VALID_V1_MD);
  assert.equal(lint.ok, true, lint.errors.join('\n'));
  assert.equal(lint.items.length, 5);
  assert.equal(lint.totalChanges, 5);

  const extracted = extractStructuredNotesFromMarkdown(VALID_V1_MD);
  assert.equal(extracted.winNotes[0], '!클립보드 보관함: 최근 복사한 글과 그림을 한곳에서 바로 다시 써요');
  assert.equal(extracted.macNotes[0], '클립보드 보관함: 최근 복사한 글과 그림을 한곳에서 바로 다시 써요');
  assert.ok(extracted.macNotes.every((line) => !line.startsWith('!')));
  assert.deepEqual(extracted.noteItems[0], {
    category: 'feature',
    title: '클립보드 보관함',
    summary: '최근 복사한 글과 그림을 한곳에서 바로 다시 써요',
  });
});

test('AI-Slop 과장어, 느낌표, 32자 초과 설명, OS 키 기호는 린트에서 거부한다', () => {
  const badMd = `
| **노트 1** | \`feature\` | \`혁신적인 새 도구!\` | \`놀랍고 완벽한 사용자 경험으로 매끄러운 워크플로우를 지금 바로 만나보세요.\` |
`;
  const lint = lintReleaseNotesMarkdown(badMd);
  assert.equal(lint.ok, false);
  assert.ok(lint.errors.some((e) => e.includes('금지 표현')));
  assert.ok(lint.errors.some((e) => e.includes('한 줄 설명 길이')));
  assert.ok(lint.errors.some((e) => e.includes('마침표')));

  const osSymMd = `
| **노트 1** | \`polish\` | \`단축키 표시\` | \`⌥V 키로 보관함을 바로 열어요\` |
`;
  const osLint = lintReleaseNotesMarkdown(osSymMd);
  assert.equal(osLint.ok, false);
  assert.ok(osLint.errors.some((e) => e.includes('OS 전용 키 기호')));
});

test('구버전 평문 노트는 결정적으로 카테고리/제목/설명으로 분리된다', () => {
  assert.deepEqual(splitLegacyLineToItem('클립보드 보관함: 최근 복사한 글을 다시 써요', 0), {
    category: 'feature',
    title: '클립보드 보관함',
    summary: '최근 복사한 글을 다시 써요',
  });
  assert.deepEqual(splitLegacyLineToItem('트레이 메뉴가 좁아지던 문제를 고쳤어요', 2), {
    category: 'fix',
    title: '트레이 메뉴가 좁아지던 문제를 고쳤어요',
    summary: '',
  });
});
