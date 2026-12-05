# 안내 사이트(shookshok.link) 배포

`site/` 폴더를 Cloudflare 정적 Worker `shookshok-site`로 올린다. `infra/site/worker.mjs`는 `www.shookshok.link`를 대표 주소 `shookshok.link`로 301 이동시키는 일만 하고, 나머지 요청은 정적 파일로 넘긴다(배포 뒤 `반영 확인` 단계가 이동을 확인). `main`에서 `site/`·`infra/site/`가 바뀌면 GitHub Actions(`.github/workflows/site-deploy.yml`)가 자동으로 배포하고, 주요 주소가 200인지 확인한다. 내려받기 단추는 릴리스마다 브라우저에서 최신 판 파일을 찾으므로(`site/assets/release-links.js`), 릴리스할 때마다 다시 올릴 필요는 없다.

## 처음 한 번 — `shookshok.link`가 있는 Cloudflare 계정 주인

1. **설정 대조**: `infra/site/wrangler.toml`이 지금 쓰는 배포 설정과 같은지 본다 — Worker 이름(`shookshok-site`), 연결 도메인(`shookshok.link`·`www.shookshok.link`), `workers_dev`. 다르면 이 파일을 고치는 PR을 낸다.
2. **API 토큰 만들기**: Cloudflare 대시보드 → 오른쪽 위 프로필 → **My Profile → API Tokens → Create Token → "Edit Cloudflare Workers" 템플릿** → Account Resources는 이 계정, Zone Resources는 `shookshok.link`만 → **Create Token** → 값 복사(한 번만 보인다).
3. **계정 ID 확인**: 대시보드 **Workers & Pages** 화면 오른쪽의 **Account ID**.
4. **저장소 비밀 넣기**(저장소 관리자): GitHub 저장소 **Settings → Secrets and variables → Actions → New repository secret**에 아래 두 개를 넣는다. 토큰을 다른 사람에게 전할 때는 채팅·메일 평문 대신 비밀번호 관리자 공유 기능을 쓴다.
   - `CLOUDFLARE_API_TOKEN`: 2의 토큰
   - `CLOUDFLARE_ACCOUNT_ID`: 3의 계정 ID
5. **첫 배포**: 저장소 **Actions → site-deploy → Run workflow**. 끝에 `반영 확인` 단계가 `/`·`/privacy/`·`/support/`·`/assets/release-links.js`의 200을 확인한다.

비밀이 없으면 이 작업은 실패하지 않고 건너뛴다.

## 손으로 올릴 때

`shookshok.link` 계정으로 `npx wrangler@4.170.0 login` 뒤 저장소 루트에서:

```sh
npx wrangler@4.170.0 deploy --config infra/site/wrangler.toml
```

## 되돌리기

Cloudflare 대시보드 → Workers & Pages → `shookshok-site` → **Deployments**에서 이전 판을 골라 **Rollback**.
