// 확정 10종 칠판 시안으로부터 WebP 에셋 팩(전략 A 타일 · 전략 B 9-Slice · 전략 C 4버킷 · 썸네일)을 생성한다.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const OUT_DIR = path.join(ROOT, 'packages/ink-ui/src/lib/assets/boards');
const srcArg = process.argv.find((a) => a.startsWith('--src='))?.slice(6);
const SRC_DIR = srcArg || process.env.BOARD_SRC_DIR || '';
if (!SRC_DIR || !fs.existsSync(SRC_DIR)) {
  console.error('원본 칠판 시안 폴더가 필요합니다: BOARD_SRC_DIR=<dir> 또는 --src=<dir>');
  process.exit(2);
}
const TMP_DIR = fs.mkdtempSync(path.join(os.tmpdir(), 'shookshok-board-assets-'));

const BOARDS = [
  { id: 'white-dot', file: 'wb-2-microdot.jpg', strategy: 'A' },
  { id: 'white-frame', file: 'wb-4-slim-frame.jpg', strategy: 'B' },
  { id: 'paper-dot', file: 'wp-1-ivory-dot.jpg', strategy: 'A' },
  { id: 'paper-grid', file: 'wp-2-arch-grid.jpg', strategy: 'A' },
  { id: 'paper-ruled', file: 'wp-3-editorial-ruled.jpg', strategy: 'A' },
  { id: 'green-chalk', file: 'gb-2-velvet-chalk.jpg', strategy: 'C' },
  { id: 'green-wood', file: 'gb-4-wood-trim.jpg', strategy: 'B' },
  { id: 'black-slate', file: 'bb-2-artisan-chalk.jpg', strategy: 'C' },
  { id: 'black-dot', file: 'bb-3-dark-dot.jpg', strategy: 'A' },
  { id: 'blue-dot', file: 'bp-3-nordic-dot.jpg', strategy: 'A' },
];

fs.mkdirSync(OUT_DIR, { recursive: true });

// Swift CoreGraphics 헬퍼: 전략 A/B 무패턴 Seamless 512x512 타일 + 전략 B 9-Slice 아틀라스 + 전략 C 고주파 그레인 생성
const swiftCode = `
import Foundation
import ImageIO
import CoreGraphics

func loadRGBA(_ path: String) -> (w: Int, h: Int, buf: [UInt8]) {
    let url = URL(fileURLWithPath: path)
    let src = CGImageSourceCreateWithURL(url as CFURL, nil)!
    let cg = CGImageSourceCreateImageAtIndex(src, 0, nil)!
    let w = cg.width, h = cg.height
    var buf = [UInt8](repeating: 0, count: w * h * 4)
    let cs = CGColorSpace(name: CGColorSpace.sRGB)!
    let ctx = CGContext(data: &buf, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
    return (w, h, buf)
}

func savePNG(_ path: String, w: Int, h: Int, buf: [UInt8]) {
    let cs = CGColorSpace(name: CGColorSpace.sRGB)!
    var copy = buf
    let ctx = CGContext(data: &copy, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let cg = ctx.makeImage()!
    let url = URL(fileURLWithPath: path)
    let dst = CGImageDestinationCreateWithURL(url as CFURL, "public.png" as CFString, 1, nil)!
    CGImageDestinationAddImage(dst, cg, nil)
    CGImageDestinationFinalize(dst)
}

func clampU8(_ v: Double) -> UInt8 {
    return UInt8(max(0, min(255, Int(v.rounded()))))
}

// 사분위 기반 아웃라이어 제거 후 512x512 Seamless 타일 생성 (도트/모눈/줄 제거, 원 시안 바탕 색감+미세 결 유지)
func makeSeamlessMaterialTile(srcPath: String, outPath: String, id: String) {
    let (w, h, buf) = loadRGBA(srcPath)
    let tw = 512, th = 512
    let x0 = (w - tw) / 2
    let y0 = (h - th) / 2

    // 1. 크롭 영역에서 배경 아웃라이어(도트/줄) 필터링: 9x9 이웃 중 중앙값 근사(사분위 평균)
    var clean = [Double](repeating: 0, count: tw * th * 3)
    var avgR = 0.0, avgG = 0.0, avgB = 0.0
    for ty in 0..<th {
        for tx in 0..<tw {
            let sx = x0 + tx, sy = y0 + ty
            var samples: [(l: Double, r: Double, g: Double, b: Double)] = []
            samples.reserveCapacity(25)
            for dy in stride(from: -4, through: 4, by: 2) {
                for dx in stride(from: -4, through: 4, by: 2) {
                    let px = max(0, min(w - 1, sx + dx))
                    let py = max(0, min(h - 1, sy + dy))
                    let idx = (py * w + px) * 4
                    let r = Double(buf[idx]), g = Double(buf[idx+1]), b = Double(buf[idx+2])
                    samples.append((0.299*r + 0.587*g + 0.114*b, r, g, b))
                }
            }
            samples.sort { $0.l < $1.l }
            // 중간 50% (인덱스 6..18) 평균으로 도트/격자 극단값 완전 제거
            var sr = 0.0, sg = 0.0, sb = 0.0
            for k in 6...18 {
                sr += samples[k].r; sg += samples[k].g; sb += samples[k].b
            }
            let mr = sr / 13.0, mg = sg / 13.0, mb = sb / 13.0
            let ci = (ty * tw + tx) * 3
            clean[ci] = mr; clean[ci+1] = mg; clean[ci+2] = mb
            avgR += mr; avgG += mg; avgB += mb
        }
    }
    let total = Double(tw * th)
    avgR /= total; avgG /= total; avgB /= total

    // 2. 저주파 비네팅 드리프트 제거(평균색 중심으로 정규화하되 미세 질감 편차 65%만 보존) + 경계 64px 4방향 주기 블렌딩(Seamless)
    var out = [UInt8](repeating: 255, count: tw * th * 4)
    // 결정적 고주파 미세 입자(타일 주기 512로 완벽 Seamless) + 추출된 재질 편차
    func hash(_ x: Int, _ y: Int, _ seed: Int) -> Double {
        var n = (x &* 374761393) &+ (y &* 668265263) &+ (seed &* 1442695041)
        n = (n ^ (n >> 13)) &* 1274126177
        n = n ^ (n >> 16)
        return Double(n & 0xFFFF) / 65535.0 - 0.5
    }

    let grainAmp = (id == "black-dot" || id == "blue-dot") ? 2.2 : (id.hasPrefix("paper") ? 2.8 : 1.6)
    for ty in 0..<th {
        for tx in 0..<tw {
            // 256px shift cross-fade: tx=0,511 경계에서 wx=1이 되어 중앙부(tx=256) 연속 픽셀이 맞닿게 해 이음새 0 보장
            let tx2 = (tx + tw / 2) % tw
            let ty2 = (ty + th / 2) % th
            let wx = 0.5 + 0.5 * cos(2.0 * .pi * Double(tx) / Double(tw))
            let wy = 0.5 + 0.5 * cos(2.0 * .pi * Double(ty) / Double(th))

            func sampleClean(_ x: Int, _ y: Int) -> (Double, Double, Double) {
                let i = (y * tw + x) * 3
                return (clean[i] - avgR, clean[i+1] - avgG, clean[i+2] - avgB)
            }
            let c00 = sampleClean(tx, ty)
            let c10 = sampleClean(tx2, ty)
            let c01 = sampleClean(tx, ty2)
            let c11 = sampleClean(tx2, ty2)
            let dr = ((c00.0*(1-wx) + c10.0*wx)*(1-wy) + (c01.0*(1-wx) + c11.0*wx)*wy) * 0.45
            let dg = ((c00.1*(1-wx) + c10.1*wx)*(1-wy) + (c01.1*(1-wx) + c11.1*wx)*wy) * 0.45
            let db = ((c00.2*(1-wx) + c10.2*wx)*(1-wy) + (c01.2*(1-wx) + c11.2*wx)*wy) * 0.45

            let gNoise = hash(tx, ty, 17) * grainAmp
            let oi = (ty * tw + tx) * 4
            out[oi]   = clampU8(avgR + dr + gNoise)
            out[oi+1] = clampU8(avgG + dg + gNoise)
            out[oi+2] = clampU8(avgB + db + gNoise)
            out[oi+3] = 255
        }
    }
    savePNG(outPath, w: tw, h: th, buf: out)
}

// 전략 B 9-Slice 아틀라스 생성 (560x128, slice=20):
//  - 코너 TL(0,0), TR(24,0), BL(48,0), BR(72,0) 각 20x20
//  - Top(0,32, 512x20), Bottom(0,60, 512x20) — 중앙 직선부 512px 단일 조각 (이음새 선 0)
//  - Left(516,0, 20x128), Right(540,0, 20x128) — 중앙 직선부 128px(샘플링 256->128)
func makeNineSliceAtlas(srcPath: String, outPath: String) {
    let (w, h, buf) = loadRGBA(srcPath)
    let s = 20
    let aw = 560, ah = 128
    var atlas = [UInt8](repeating: 0, count: aw * ah * 4)

    func copyRect(sx0: Int, sy0: Int, sw: Int, sh: Int, dx0: Int, dy0: Int, dw: Int, dh: Int, fadeSide: String) {
        for y in 0..<dh {
            for x in 0..<dw {
                let sx = sx0 + (x * sw) / dw
                let sy = sy0 + (y * sh) / dh
                let i = (sy * w + sx) * 4
                let r = Double(buf[i]), g = Double(buf[i+1]), b = Double(buf[i+2])
                var a = 255.0
                switch fadeSide {
                case "bottom": if y >= dh - 2 { a = 255.0 * Double(dh - y) / 2.0 }
                case "top": if y < 2 { a = 255.0 * Double(y + 1) / 2.0 }
                case "right": if x >= dw - 2 { a = 255.0 * Double(dw - x) / 2.0 }
                case "left": if x < 2 { a = 255.0 * Double(x + 1) / 2.0 }
                case "tl":
                    let d = min(x >= dw - 2 ? Double(dw - x) / 2.0 : 1.0, y >= dh - 2 ? Double(dh - y) / 2.0 : 1.0)
                    a = 255.0 * d
                case "tr":
                    let d = min(x < 2 ? Double(x + 1) / 2.0 : 1.0, y >= dh - 2 ? Double(dh - y) / 2.0 : 1.0)
                    a = 255.0 * d
                case "bl":
                    let d = min(x >= dw - 2 ? Double(dw - x) / 2.0 : 1.0, y < 2 ? Double(y + 1) / 2.0 : 1.0)
                    a = 255.0 * d
                case "br":
                    let d = min(x < 2 ? Double(x + 1) / 2.0 : 1.0, y < 2 ? Double(y + 1) / 2.0 : 1.0)
                    a = 255.0 * d
                default: break
                }
                let ai = ((dy0 + y) * aw + (dx0 + x)) * 4
                let af = max(0.0, min(1.0, a / 255.0))
                atlas[ai]   = clampU8(r * af)
                atlas[ai+1] = clampU8(g * af)
                atlas[ai+2] = clampU8(b * af)
                atlas[ai+3] = clampU8(a)
            }
        }
    }

    // 코너 20x20 (원본의 상하 프레임 두께 19px에 맞춰 20x20 추출)
    copyRect(sx0: 0, sy0: 0, sw: s, sh: s, dx0: 0, dy0: 0, dw: s, dh: s, fadeSide: "tl")
    copyRect(sx0: w - s, sy0: 0, sw: s, sh: s, dx0: 24, dy0: 0, dw: s, dh: s, fadeSide: "tr")
    copyRect(sx0: 0, sy0: h - s, sw: s, sh: s, dx0: 48, dy0: 0, dw: s, dh: s, fadeSide: "bl")
    copyRect(sx0: w - s, sy0: h - s, sw: s, sh: s, dx0: 72, dy0: 0, dw: s, dh: s, fadeSide: "br")
    // Top(0,32, 512x20), Bottom(0,60, 512x20)
    copyRect(sx0: (w - 512)/2, sy0: 0, sw: 512, sh: 19, dx0: 0, dy0: 32, dw: 512, dh: s, fadeSide: "bottom")
    copyRect(sx0: (w - 512)/2, sy0: h - 19, sw: 512, sh: 19, dx0: 0, dy0: 60, dw: 512, dh: s, fadeSide: "top")
    // Left(516,0, 20x128), Right(540,0, 20x128) — 좌우 프레임은 23px 두께이므로 22px 폭에서 20px로 리샘플
    copyRect(sx0: 0, sy0: (h - 256)/2, sw: 22, sh: 256, dx0: 516, dy0: 0, dw: s, dh: 128, fadeSide: "right")
    copyRect(sx0: w - 22, sy0: (h - 256)/2, sw: 22, sh: 256, dx0: 540, dy0: 0, dw: s, dh: 128, fadeSide: "left")

    savePNG(outPath, w: aw, h: ah, buf: atlas)
}

func makeSlateGrain(outPath: String) {
    let tw = 256, th = 256
    var out = [UInt8](repeating: 255, count: tw * th * 4)
    func hash(_ x: Int, _ y: Int) -> Double {
        var n = (x &* 374761393) &+ (y &* 668265263)
        n = (n ^ (n >> 13)) &* 1274126177
        n = n ^ (n >> 16)
        return Double(n & 0xFFFF) / 65535.0 - 0.5
    }
    for y in 0..<th {
        for x in 0..<tw {
            let v = clampU8(128.0 + hash(x, y) * 28.0)
            let i = (y * tw + x) * 4
            out[i] = v; out[i+1] = v; out[i+2] = v; out[i+3] = 255
        }
    }
    savePNG(outPath, w: tw, h: th, buf: out)
}

let args = CommandLine.arguments
let mode = args[1]
if mode == "tile" {
    makeSeamlessMaterialTile(srcPath: args[2], outPath: args[3], id: args[4])
} else if mode == "nineslice" {
    makeNineSliceAtlas(srcPath: args[2], outPath: args[3])
} else if mode == "grain" {
    makeSlateGrain(outPath: args[2])
}
`;

try {
const swiftScript = path.join(TMP_DIR, 'gen.swift');
fs.writeFileSync(swiftScript, swiftCode);
const swiftBin = path.join(TMP_DIR, 'gen-bin');
execFileSync('swiftc', ['-O', swiftScript, '-o', swiftBin], { stdio: 'inherit' });

for (const b of BOARDS) {
  const src = path.join(SRC_DIR, b.file);
  if (!fs.existsSync(src)) {
    throw new Error(`원본 시안 누락: ${src}`);
  }

  // 1) 모든 10종 썸네일 (240x135 WebP) — 패턴·테두리가 작은 카드에서도 또렷하도록 언샵 보정 후 WebP Q90
  const thumbPng = path.join(TMP_DIR, `${b.id}-thumb.png`);
  const thumbWebp = path.join(OUT_DIR, `${b.id}-thumb.webp`);
  execFileSync('magick', [src, '-filter', 'Catrom', '-resize', '240x135!', '-unsharp', '0x0.7+0.6+0.02', thumbPng]);
  execFileSync('cwebp', ['-quiet', '-q', '90', thumbPng, '-o', thumbWebp]);

  if (b.strategy === 'A') {
    const tilePng = path.join(TMP_DIR, `${b.id}-tile.png`);
    const tileWebp = path.join(OUT_DIR, `${b.id}-tile.webp`);
    execFileSync(swiftBin, ['tile', src, tilePng, b.id]);
    execFileSync('cwebp', ['-quiet', '-q', '92', tilePng, '-o', tileWebp]);
  } else if (b.strategy === 'B') {
    const tilePng = path.join(TMP_DIR, `${b.id}-tile.png`);
    const tileWebp = path.join(OUT_DIR, `${b.id}-tile.webp`);
    execFileSync(swiftBin, ['tile', src, tilePng, b.id]);
    execFileSync('cwebp', ['-quiet', '-q', '92', tilePng, '-o', tileWebp]);

    const atlasPng = path.join(TMP_DIR, `${b.id}-frame.png`);
    const atlasWebp = path.join(OUT_DIR, `${b.id}-frame.webp`);
    execFileSync(swiftBin, ['nineslice', src, atlasPng]);
    execFileSync('cwebp', ['-quiet', '-q', '95', '-alpha_q', '100', atlasPng, '-o', atlasWebp]);
  } else if (b.strategy === 'C') {
    // standard 2560x1440
    const stdPng = path.join(TMP_DIR, `${b.id}-standard.png`);
    const stdWebp = path.join(OUT_DIR, `${b.id}-standard.webp`);
    execFileSync('magick', [src, '-filter', 'Lanczos', '-resize', '2560x1440!', stdPng]);
    execFileSync('cwebp', ['-quiet', '-q', '86', stdPng, '-o', stdWebp]);

    // wide 3440x1440 (중앙 2560 + 좌우 각 440px 미러 블렌드 확장 -> 크롭 0%)
    const widePng = path.join(TMP_DIR, `${b.id}-wide.png`);
    const wideWebp = path.join(OUT_DIR, `${b.id}-wide.webp`);
    execFileSync('magick', [
      stdPng,
      '(', '-clone', '0', '-crop', '440x1440+0+0', '+repage', '-flop', ')',
      '(', '-clone', '0', '-crop', '440x1440+2120+0', '+repage', '-flop', ')',
      '-delete', '0',
      '(', '-clone', '0', stdPng, '-clone', '1', '+append', ')',
      '-delete', '0,1',
      widePng,
    ]);
    execFileSync('cwebp', ['-quiet', '-q', '86', widePng, '-o', wideWebp]);

    // superwide 5120x1440 (wide 좌우 각 840px 미러 확장 -> 32:9 크롭 0%)
    const swPng = path.join(TMP_DIR, `${b.id}-superwide.png`);
    const swWebp = path.join(OUT_DIR, `${b.id}-superwide.webp`);
    execFileSync('magick', [
      widePng,
      '(', '-clone', '0', '-crop', '840x1440+0+0', '+repage', '-flop', ')',
      '(', '-clone', '0', '-crop', '840x1440+2600+0', '+repage', '-flop', ')',
      '-delete', '0',
      '(', '-clone', '0', widePng, '-clone', '1', '+append', ')',
      '-delete', '0,1',
      swPng,
    ]);
    execFileSync('cwebp', ['-quiet', '-q', '84', swPng, '-o', swWebp]);

    // portrait 1440x2560 (90도 회전 + 1440x2560 Lanczos)
    const portPng = path.join(TMP_DIR, `${b.id}-portrait.png`);
    const portWebp = path.join(OUT_DIR, `${b.id}-portrait.webp`);
    execFileSync('magick', [stdPng, '-rotate', '90', '-filter', 'Lanczos', '-resize', '1440x2560!', portPng]);
    execFileSync('cwebp', ['-quiet', '-q', '86', portPng, '-o', portWebp]);
  }
}

// 공용 고주파 슬레이트 그레인 (256x256)
const grainPng = path.join(TMP_DIR, 'slate-grain.png');
const grainWebp = path.join(OUT_DIR, 'slate-grain.webp');
execFileSync(swiftBin, ['grain', grainPng]);
execFileSync('cwebp', ['-quiet', '-q', '90', grainPng, '-o', grainWebp]);
} finally {
  fs.rmSync(TMP_DIR, { recursive: true, force: true });
}
console.log('Generated board assets in:', path.relative(ROOT, OUT_DIR));
