// 내보내기용 앱 이름표: 화면 표와 같은 이름표 함수를 지금 화면 언어로 쓴다.
// adminStatsExport.js가 이름표를 받지 못했을 때만 동적으로 불러온다(Node 시험은 이 파일을 거치지 않는다).
import { t } from '../i18n/index.svelte.js';
import { archLabel, channelLabel, label, toolName } from '../components/adminStats/format.js';
import { detailLabel } from '../components/adminStats/labels/detail.js';
import { eventLabel } from '../components/adminStats/labels/events.js';
import {
  siteDeviceLabel,
  sitePathLabel,
  sitePlacementLabel,
  siteReferrerLabel,
  siteTargetLabel,
} from '../components/adminStats/labels/site.js';
import { settingKeyLabel, surfaceLabel } from '../components/adminStats/labels/ux.js';

/** @returns {import('./adminStatsExport.js').ExportLabels} */
export function appExportLabels() {
  return {
    t: (key, params) => t(key, params),
    toolName,
    detailLabel: (category, metric) => detailLabel(category, metric).label,
    channelLabel,
    archLabel,
    surfaceLabel,
    settingKeyLabel: (action, key) => settingKeyLabel(action, key).label,
    eventLabel,
    sitePathLabel,
    siteReferrerLabel,
    siteDeviceLabel,
    siteTargetLabel,
    sitePlacementLabel,
    updateActionLabel: (action) => label('releaseTab.step', action),
    deferReasonLabel: (reason) => label('releaseTab.deferReason', reason),
    waitedBucketLabel: (bucket) => label('releaseTab.waitedBucket', bucket),
  };
}
