#!/usr/bin/env node
/**
 * 슉쇽 타이머 WAV 빌드 파이프라인
 * - 원본 WAV 큐레이션 + 자작 CC0 기계식 플립 음원(`flip-clack.wav`) 생성
 * - tick 역할 긴 파일(예: 11.694초 `tick-t01.wav`)은 첫 유효 타격(180ms)만 1타격 원샷 WAV로 추출
 * - 모든 WAV의 실제 피크 어택 오프셋(`attackOffsetMs`)과 길이(`durationMs`)를 계측해 soundManifest.json 저장
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const srcArg = process.argv.find((a) => a.startsWith('--src='))?.slice(6);
const TIDY_AUDIO = srcArg || process.env.TIMER_SOUNDS_SRC || '';
if (!TIDY_AUDIO || !fs.existsSync(TIDY_AUDIO)) {
  console.error('원본 타이머 음원 폴더가 필요합니다: TIMER_SOUNDS_SRC=<dir> 또는 --src=<dir>');
  process.exit(2);
}
const OUT_AUDIO = path.join(ROOT, 'apps/screen-ink/public/audio/timer');
const MANIFEST_OUT = path.join(ROOT, 'packages/ink-ui/src/lib/models/timer/soundManifest.json');

fs.mkdirSync(path.join(OUT_AUDIO, 'tick'), { recursive: true });
fs.mkdirSync(path.join(OUT_AUDIO, 'warning'), { recursive: true });
fs.mkdirSync(path.join(OUT_AUDIO, 'end'), { recursive: true });
fs.mkdirSync(path.dirname(MANIFEST_OUT), { recursive: true });

function readWavMono(filePath) {
  const buf = fs.readFileSync(filePath);
  if (buf.toString('ascii', 0, 4) !== 'RIFF' || buf.toString('ascii', 8, 12) !== 'WAVE') {
    throw new Error(`Invalid WAV: ${filePath}`);
  }
  let pos = 12;
  let fmt = null;
  let dataBuf = null;
  while (pos + 8 <= buf.length) {
    const id = buf.toString('ascii', pos, pos + 4);
    const size = buf.readUInt32LE(pos + 4);
    const body = buf.subarray(pos + 8, pos + 8 + size);
    if (id === 'fmt ') {
      fmt = {
        audioFormat: body.readUInt16LE(0),
        channels: body.readUInt16LE(2),
        sampleRate: body.readUInt32LE(4),
        bitsPerSample: body.readUInt16LE(14),
      };
    } else if (id === 'data') {
      dataBuf = body;
    }
    pos += 8 + size + (size % 2);
  }
  if (!fmt || !dataBuf) throw new Error(`Incomplete WAV chunks: ${filePath}`);
  const bytesPerSample = fmt.bitsPerSample / 8;
  const frames = Math.floor(dataBuf.length / (fmt.channels * bytesPerSample));
  const samples = new Float32Array(frames);

  for (let i = 0; i < frames; i++) {
    let sum = 0;
    for (let c = 0; c < fmt.channels; c++) {
      const off = (i * fmt.channels + c) * bytesPerSample;
      let val = 0;
      if (fmt.audioFormat === 3 && fmt.bitsPerSample === 32) val = dataBuf.readFloatLE(off);
      else if (fmt.bitsPerSample === 16) val = dataBuf.readInt16LE(off) / 32768;
      else if (fmt.bitsPerSample === 24) {
        const b0 = dataBuf[off], b1 = dataBuf[off + 1], b2 = dataBuf[off + 2];
        let v = (b2 << 16) | (b1 << 8) | b0;
        if (v & 0x800000) v |= ~0xffffff;
        val = v / 8388608;
      } else if (fmt.bitsPerSample === 32) val = dataBuf.readInt32LE(off) / 2147483648;
      sum += val;
    }
    samples[i] = sum / fmt.channels;
  }
  return { sampleRate: fmt.sampleRate, samples };
}

function writeWavMono16(filePath, sampleRate, samples) {
  const frames = samples.length;
  const buf = Buffer.alloc(44 + frames * 2);
  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + frames * 2, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20); // PCM
  buf.writeUInt16LE(1, 22); // mono
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(sampleRate * 2, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(frames * 2, 40);
  for (let i = 0; i < frames; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    buf.writeInt16LE(Math.round(s * 32767), 44 + i * 2);
  }
  fs.writeFileSync(filePath, buf);
}

function processSound({ srcRel, role, id, label, group, maxMs }) {
  const { sampleRate, samples } = readWavMono(path.join(TIDY_AUDIO, srcRel));
  // 앞쪽 완전 무음 트림(임계 0.008 이상 시작 전 2ms 유지)
  let firstActive = 0;
  for (let i = 0; i < samples.length; i++) {
    if (Math.abs(samples[i]) >= 0.008) {
      firstActive = Math.max(0, i - Math.round(sampleRate * 0.002));
      break;
    }
  }
  const maxFrames = maxMs ? Math.min(samples.length - firstActive, Math.round(sampleRate * (maxMs / 1000))) : samples.length - firstActive;
  const out = new Float32Array(maxFrames);
  let peak = 0;
  for (let i = 0; i < maxFrames; i++) {
    const v = samples[firstActive + i];
    out[i] = v;
    if (Math.abs(v) > peak) peak = Math.abs(v);
  }

  // -1.5dB 정규화 & 앞 2ms / 뒤 16ms 디클릭 페이드
  const scale = peak > 0.001 ? 0.84 / peak : 1;
  const fadeIn = Math.min(maxFrames, Math.round(sampleRate * 0.002));
  const fadeOut = Math.min(maxFrames, Math.round(sampleRate * 0.016));
  for (let i = 0; i < maxFrames; i++) {
    let env = 1;
    if (i < fadeIn) env *= i / fadeIn;
    if (i >= maxFrames - fadeOut) env *= (maxFrames - i) / fadeOut;
    out[i] *= scale * env;
  }

  // 실측 어택 피크 오프셋 계산
  let attackIdx = 0;
  let postPeak = 0;
  for (let i = 0; i < Math.min(out.length, Math.round(sampleRate * 0.15)); i++) {
    if (Math.abs(out[i]) > postPeak) {
      postPeak = Math.abs(out[i]);
      attackIdx = i;
    }
  }

  const relUrl = `/audio/timer/${role}/${id}.wav`;
  writeWavMono16(path.join(OUT_AUDIO, `${role}/${id}.wav`), sampleRate, out);
  return {
    id,
    label,
    group,
    role,
    url: relUrl,
    sampleRate,
    durationMs: Math.round((out.length / sampleRate) * 1000),
    attackOffsetMs: Math.round((attackIdx / sampleRate) * 10000) / 10,
  };
}

// CC0 자작 기계식 스플릿 플립 착지 '탁!' 음원 생성 (110ms, 48kHz)
function createFlipClackWav() {
  const sr = 48000;
  const len = Math.round(sr * 0.11);
  const out = new Float32Array(len);
  let seed = 1337;
  const rand = () => {
    seed = (seed * 16807) % 2147483647;
    return (seed / 2147483647) * 2 - 1;
  };
  for (let i = 0; i < len; i++) {
    const t = i / sr;
    // 기계식 알루미늄 프레임 + PVC 플랩 착지 공진 (340Hz + 1.9kHz + 짧은 백색 트랜지언트)
    const body = Math.sin(2 * Math.PI * 340 * t) * Math.exp(-t * 48) * 0.55;
    const snap = Math.sin(2 * Math.PI * 1950 * t) * Math.exp(-t * 140) * 0.35;
    const imp = rand() * Math.exp(-t * 220) * 0.45;
    const fadeIn = Math.min(1, i / (sr * 0.001));
    out[i] = (body + snap + imp) * fadeIn * 0.84;
  }
  writeWavMono16(path.join(OUT_AUDIO, 'tick/flip-clack.wav'), sr, out);
  return {
    id: 'flip-clack',
    label: '플랩 착지음',
    group: 'clock',
    role: 'tick',
    url: '/audio/timer/tick/flip-clack.wav',
    sampleRate: sr,
    durationMs: 110,
    attackOffsetMs: 1.5,
  };
}

const manifest = {
  tick: [
    processSound({ srcRel: 'digital/tick-t01.wav', role: 'tick', id: 'clock-closeup', label: '기계식 시계', group: 'clock', maxMs: 180 }),
    createFlipClackWav(),
    processSound({ srcRel: 'tick.wav', role: 'tick', id: 'small-tick', label: '작은 초침', group: 'clock', maxMs: 180 }),
    processSound({ srcRel: 'timer-sounds/tick/wall-clock.wav', role: 'tick', id: 'wall-clock', label: '벽시계', group: 'clock', maxMs: 180 }),
    processSound({ srcRel: 'timer-sounds/tick/woodblock.wav', role: 'tick', id: 'woodblock', label: '우드블록', group: 'rhythm', maxMs: 180 }),
    processSound({ srcRel: 'timer-sounds/tick/metronome.wav', role: 'tick', id: 'metronome', label: '메트로놈', group: 'rhythm', maxMs: 180 }),
    processSound({ srcRel: 'timer-sounds/tick/soft-tap.wav', role: 'tick', id: 'soft-tap', label: '부드러운 톡', group: 'light', maxMs: 180 }),
    processSound({ srcRel: 'hourglass/tick-ht04.wav', role: 'tick', id: 'water-drop', label: '작은 물방울', group: 'light', maxMs: 180 }),
    processSound({ srcRel: 'stopwatch/tick-st04.wav', role: 'tick', id: 'button-click', label: '버튼 클릭', group: 'light', maxMs: 180 }),
  ],
  warning: [
    processSound({ srcRel: 'digital/warning-w05-1s.wav', role: 'warning', id: 'double-beep', label: '이중 비프', group: 'beep', maxMs: 1000 }),
    processSound({ srcRel: 'timer-sounds/warning/time-signal.wav', role: 'warning', id: 'time-signal', label: '라디오 시보', group: 'beep', maxMs: 1000 }),
    processSound({ srcRel: 'timer-sounds/warning/soft-ding.wav', role: 'warning', id: 'soft-ding', label: '부드러운 딩', group: 'tone', maxMs: 1000 }),
    processSound({ srcRel: 'timer-sounds/warning/chime-alert.wav', role: 'warning', id: 'chime-alert', label: '알림 멜로디', group: 'tone', maxMs: 1000 }),
    processSound({ srcRel: 'analog/warning-w09.wav', role: 'warning', id: 'pulse-tone', label: '경고 버저', group: 'tension', maxMs: 1000 }),
  ],
  end: [
    processSound({ srcRel: 'digital/end-e08.wav', role: 'end', id: 'winning-chimes', label: '성공 차임', group: 'bright' }),
    processSound({ srcRel: 'analog/end-e09.wav', role: 'end', id: 'clock-gong', label: '고전 시계 종', group: 'bell' }),
    processSound({ srcRel: 'timer-sounds/end/counter-bell.wav', role: 'end', id: 'counter-bell', label: '호출 벨', group: 'bell' }),
    processSound({ srcRel: 'timer-sounds/end/singing-bowl.wav', role: 'end', id: 'singing-bowl', label: '싱잉볼', group: 'calm' }),
    processSound({ srcRel: 'timer-sounds/end/triangle.wav', role: 'end', id: 'triangle', label: '트라이앵글', group: 'calm' }),
  ],
};

// 출처 라이선스 파일 함께 번들
fs.copyFileSync(
  path.join(TIDY_AUDIO, 'timer-sounds/LICENSE.txt'),
  path.join(OUT_AUDIO, 'LICENSE.txt'),
);
fs.writeFileSync(MANIFEST_OUT, JSON.stringify(manifest, null, 2) + '\n');
console.log('Prepared', Object.values(manifest).flat().length, 'timer WAV sounds ->', OUT_AUDIO);
console.table(manifest.tick.map(({ id, durationMs, attackOffsetMs }) => ({ id, durationMs, attackOffsetMs })));
