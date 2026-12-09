// 요소 라벨 키 규칙: 같은 대상의 스타일 변형은 한 라벨을 공유한다.
// - 이모지: conceptId(유니코드 코드포인트) 그대로.
// - 그 밖: 아이디의 이름 부분에서 스타일 접미사를 떼고 낱말 사이를 공백으로 바꾼 기본 이름.

const STYLE_SUFFIX =
  /[-_ ](bold-duotone|duotone|outline|outlined|line|linear|bold|broken|filled|fill|solid|light|thin|regular|twotone|two-tone|sharp|round|rounded|color|colored|flat|3d)$/;

/** @param {{ id: string, conceptId?: string | null }} entry */
export function labelKey(entry) {
  if (entry.conceptId) return `c:${entry.conceptId}`;
  const id = String(entry.id);
  let name = (id.includes(':') ? id.slice(id.indexOf(':') + 1) : id).toLowerCase();
  for (let i = 0; i < 3; i++) name = name.replace(STYLE_SUFFIX, '');
  return name.replace(/[-_]+/g, ' ').replace(/\s+/g, ' ').trim();
}
