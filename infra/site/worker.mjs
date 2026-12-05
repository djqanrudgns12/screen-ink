// 안내 사이트 Worker: www.shookshok.link 로 들어오면 대표 주소(shookshok.link)로 영구 이동(301)시키고,
// 나머지는 site/ 정적 파일을 그대로 준다. 검색엔진이 두 주소를 중복 문서로 보지 않게 한다.
export const CANONICAL_HOST = 'shookshok.link';

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.hostname === `www.${CANONICAL_HOST}`) {
      url.hostname = CANONICAL_HOST;
      url.protocol = 'https:';
      return Response.redirect(url.toString(), 301);
    }
    return env.ASSETS.fetch(request);
  },
};
