//! Windows 스크롤 캡처 실기 검증 도구.
//!
//! 서비스(`InkService`)와 동일한 `WindowsScreen` · `ScrollStitcher` · `vertical_scroll_match` 규칙으로
//! 지정한 물리 픽셀 사각형을 세로 스크롤하며 이어 붙이고, 준비 결과·단계별 오프셋·누적 높이·종료 사유를
//! 표준 출력에 한 줄씩 찍은 뒤 결과 PNG를 저장한다.
//!
//! 사용법(PowerShell 한 줄 예 — 메모장·브라우저 등 긴 문서를 열어 두고 실행, 커서를 움직이므로 주의):
//! ```powershell
//! cargo run -p ink-platform-windows --example scroll_probe -- --rect 200,200,720,900 --out $env:TEMP\scroll_probe.png --max-steps 20 --settle-ms 350 --delay-ms 1500
//! ```
//!
//! 인자:
//! - `--rect x,y,w,h`     : 캡처할 가상 화면 물리 px 사각형(필수)
//! - `--out <png 경로>`   : 저장할 PNG 파일 경로(필수)
//! - `--max-steps N`      : 최대 휠 단계 수(기본 `MAX_SCROLL_STEPS` = 80)
//! - `--settle-ms ms`     : 휠 뒤 대기 시간 ms(기본 `SCROLL_SETTLE_MS` = 350)
//! - `--delay-ms ms`      : 시작 전 대기 시간 ms(기본 0 — 창 전환 여유용)
//! - `--dump-dir <폴더>`  : 지정 시 단계마다 원본 프레임을 `frame-<k>-<w>x<h>.bgra`로 저장(선택)

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    if let Err(e) = win::run() {
        eprintln!("scroll_probe 오류: {e}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod win {
    use ink_app::{
        MonitorProbe, ScreenSource, ScrollFrameOutcome, ScrollStitcher, MAX_SCROLL_SKIPS, MAX_SCROLL_STEPS, MIN_SCROLL_H_PT, MIN_SCROLL_W_PT,
        SCROLL_CURSOR_SLOP, SCROLL_SETTLE_MS,
    };
    use ink_domain::geometry::{PhysPoint, PhysRect};
    use ink_platform_windows::screen::WindowsScreen;
    use std::io::{BufWriter, Write};
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use windows_sys::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };

    struct Args {
        rect: PhysRect,
        out: PathBuf,
        max_steps: u32,
        settle_ms: u64,
        delay_ms: u64,
        dump_dir: Option<PathBuf>,
    }

    fn parse_rect(raw: &str) -> Result<PhysRect, String> {
        let parts: Vec<i32> = raw
            .split(',')
            .map(|s| s.trim().parse::<i32>().map_err(|_| format!("잘못된 사각형 좌표: {raw}")))
            .collect::<Result<_, _>>()?;
        let [x, y, w, h] = parts.as_slice() else {
            return Err(format!("--rect는 x,y,w,h 4개 정수여야 합니다: {raw}"));
        };
        if *w <= 0 || *h <= 0 {
            return Err(format!("너비·높이는 양수여야 합니다: {w}x{h}"));
        }
        Ok(PhysRect::new(*x, *y, *w, *h))
    }

    fn parse_args() -> Result<Args, String> {
        let mut rect: Option<PhysRect> = None;
        let mut out: Option<PathBuf> = None;
        let mut max_steps = MAX_SCROLL_STEPS;
        let mut settle_ms = SCROLL_SETTLE_MS;
        let mut delay_ms = 0u64;
        let mut dump_dir: Option<PathBuf> = None;

        let mut it = std::env::args().skip(1);
        while let Some(flag) = it.next() {
            let val = it.next().ok_or_else(|| format!("{flag} 인자 값이 없습니다"))?;
            match flag.as_str() {
                "--rect" => rect = Some(parse_rect(&val)?),
                "--out" => out = Some(PathBuf::from(val)),
                "--max-steps" => max_steps = val.parse().map_err(|_| format!("잘못된 --max-steps: {val}"))?,
                "--settle-ms" => settle_ms = val.parse().map_err(|_| format!("잘못된 --settle-ms: {val}"))?,
                "--delay-ms" => delay_ms = val.parse().map_err(|_| format!("잘못된 --delay-ms: {val}"))?,
                "--dump-dir" => dump_dir = Some(PathBuf::from(val)),
                other => return Err(format!("알 수 없는 인자: {other}")),
            }
        }
        Ok(Args {
            rect: rect.ok_or("--rect 인자가 필요합니다")?,
            out: out.ok_or("--out 인자가 필요합니다")?,
            max_steps,
            settle_ms,
            delay_ms,
            dump_dir,
        })
    }

    struct CursorGuard {
        center: PhysPoint,
        original: PhysPoint,
    }

    impl Drop for CursorGuard {
        fn drop(&mut self) {
            let screen = WindowsScreen;
            let cur = screen.cursor();
            if cur.x.abs_diff(self.center.x) <= SCROLL_CURSOR_SLOP && cur.y.abs_diff(self.center.y) <= SCROLL_CURSOR_SLOP {
                screen.set_cursor(self.original);
            }
        }
    }

    /// IEEE 802.3 CRC-32 조회표(PNG 청크 체크섬용).
    const CRC_TABLE: [u32; 256] = {
        let mut table = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                if c & 1 != 0 {
                    c = 0xEDB8_8320 ^ (c >> 1);
                } else {
                    c >>= 1;
                }
                k += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    };

    fn crc32(parts: &[&[u8]]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for part in parts {
            for &b in *part {
                let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
                crc = CRC_TABLE[idx] ^ (crc >> 8);
            }
        }
        !crc
    }

    fn adler32_update(s1: &mut u32, s2: &mut u32, bytes: &[u8]) {
        const MOD: u32 = 65_521;
        // 2048바이트마다 나머지를 구해 u32 오버플로우 없이 누적한다.
        for chunk in bytes.chunks(2048) {
            let mut a = *s1;
            let mut b = *s2;
            for &v in chunk {
                a += u32::from(v);
                b += a;
            }
            *s1 = a % MOD;
            *s2 = b % MOD;
        }
    }

    fn flush_deflate_block(idat: &mut Vec<u8>, block: &mut Vec<u8>, bfinal: bool) {
        let len = block.len() as u16;
        idat.push(u8::from(bfinal));
        idat.extend_from_slice(&len.to_le_bytes());
        idat.extend_from_slice(&(!len).to_le_bytes());
        idat.extend_from_slice(block);
        block.clear();
    }

    fn push_raw(idat: &mut Vec<u8>, block: &mut Vec<u8>, s1: &mut u32, s2: &mut u32, bytes: &[u8]) {
        let mut rest = bytes;
        while !rest.is_empty() {
            if block.len() == usize::from(u16::MAX) {
                flush_deflate_block(idat, block, false);
            }
            let take = (usize::from(u16::MAX) - block.len()).min(rest.len());
            let chunk = &rest[..take];
            block.extend_from_slice(chunk);
            adler32_update(s1, s2, chunk);
            rest = &rest[take..];
        }
    }

    fn write_chunk(out: &mut impl Write, kind: [u8; 4], data: &[u8]) -> Result<(), String> {
        let len = u32::try_from(data.len()).map_err(|_| "PNG 청크 크기 초과".to_string())?;
        let crc = crc32(&[&kind, data]);
        out.write_all(&len.to_be_bytes()).map_err(|e| format!("PNG 쓰기 실패: {e}"))?;
        out.write_all(&kind).map_err(|e| format!("PNG 쓰기 실패: {e}"))?;
        out.write_all(data).map_err(|e| format!("PNG 쓰기 실패: {e}"))?;
        out.write_all(&crc.to_be_bytes()).map_err(|e| format!("PNG 쓰기 실패: {e}"))?;
        Ok(())
    }

    /// 외부 의존성 없이 불투명 BGRA 버퍼를 표준 RGB 24bpp 무압축 PNG(zlib stored block)로 저장한다.
    fn save_bgra_png(path: &Path, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        if w == 0 || h == 0 {
            return Err("빈 이미지는 PNG로 저장할 수 없습니다".into());
        }
        let expected = (w as usize)
            .checked_mul(h as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| "이미지 크기 오버플로우".to_string())?;
        if bgra.len() < expected {
            return Err("BGRA 버퍼 길이가 부족합니다".into());
        }

        let row_bytes = (w as usize)
            .checked_mul(3)
            .and_then(|n| n.checked_add(1))
            .ok_or_else(|| "PNG 행 길이 오버플로우".to_string())?;
        let raw_total = row_bytes
            .checked_mul(h as usize)
            .ok_or_else(|| "PNG 전체 크기 오버플로우".to_string())?;
        let block_count = raw_total.div_ceil(usize::from(u16::MAX));
        let mut idat = Vec::with_capacity(2 + raw_total + block_count * 5 + 4);
        // RFC 1950 zlib 헤더(deflate 32 KiB 창, 사전 없음, 검사합 일치).
        idat.extend_from_slice(&[0x78, 0x01]);

        let mut block = Vec::with_capacity(usize::from(u16::MAX));
        let mut row_buf = vec![0u8; row_bytes];
        let mut s1: u32 = 1;
        let mut s2: u32 = 0;

        let stride = w as usize * 4;
        for y in 0..h as usize {
            let src = &bgra[y * stride..(y + 1) * stride];
            row_buf[0] = 0; // 필터 없음(None)
            for (dst, px) in row_buf[1..].chunks_exact_mut(3).zip(src.chunks_exact(4)) {
                dst[0] = px[2];
                dst[1] = px[1];
                dst[2] = px[0];
            }
            push_raw(&mut idat, &mut block, &mut s1, &mut s2, &row_buf);
        }
        flush_deflate_block(&mut idat, &mut block, true);
        let adler = (s2 << 16) | s1;
        idat.extend_from_slice(&adler.to_be_bytes());

        let file = std::fs::File::create(path).map_err(|e| format!("PNG 저장 실패: {e}"))?;
        let mut out = BufWriter::new(file);
        out.write_all(b"\x89PNG\r\n\x1a\n").map_err(|e| format!("PNG 쓰기 실패: {e}"))?;

        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&w.to_be_bytes());
        ihdr[4..8].copy_from_slice(&h.to_be_bytes());
        ihdr[8] = 8; // 비트 깊이 8
        ihdr[9] = 2; // 색 유형 RGB
        write_chunk(&mut out, *b"IHDR", &ihdr)?;
        write_chunk(&mut out, *b"IDAT", &idat)?;
        write_chunk(&mut out, *b"IEND", &[])?;
        out.flush().map_err(|e| format!("PNG 저장 실패: {e}"))
    }

    pub fn run() -> Result<(), String> {
        // 단독 실행 예제는 Tauri 매니페스트가 없으므로 Per-Monitor V2 물리 px 좌표를 직접 켠다.
        // SAFETY: 프로세스(실패 시 현재 스레드)의 DPI 인식 문맥만 설정한다.
        unsafe {
            if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            }
        }

        let args = parse_args()?;
        if args.delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(args.delay_ms));
        }

        let mut screen = WindowsScreen;
        let layout = screen.layout();
        let center = PhysPoint {
            x: args.rect.x + args.rect.w / 2,
            y: args.rect.y + args.rect.h / 2,
        };
        let monitor = layout
            .monitor_at(center)
            .filter(|m| m.bounds.intersect(&args.rect) == Some(args.rect))
            .cloned()
            .ok_or("지정한 사각형이 단일 모니터 안에 들어가지 않습니다")?;

        let min_w = (MIN_SCROLL_W_PT * monitor.scale).round() as i32;
        let min_h = (MIN_SCROLL_H_PT * monitor.scale).round() as i32;
        if args.rect.w < min_w || args.rect.h < min_h {
            return Err(format!("스크롤 최소 크기({min_w}x{min_h})보다 작습니다: {}x{}", args.rect.w, args.rect.h));
        }

        let original = screen.cursor();
        screen.set_cursor(center);
        let placed = screen.cursor();
        let _guard = CursorGuard { center: placed, original };
        if !args.rect.contains(placed) {
            return Err("커서를 영역 안으로 옮기지 못했습니다".into());
        }

        std::thread::sleep(Duration::from_millis(args.settle_ms));
        match screen.prepare_scroll_target() {
            Ok(()) => println!("prepare=ok"),
            Err(e) => {
                println!("prepare=err:{e}");
                return Err(format!("prepare_scroll_target 실패: {e}"));
            }
        }
        // 서비스(`tick_scroll_capture`의 `armed` 전이)와 같이 창 활성화 직후 한 박자 기다린다.
        std::thread::sleep(Duration::from_millis(args.settle_ms));

        let w = args.rect.w as u32;
        let h = args.rect.h as u32;
        if let Some(dir) = &args.dump_dir {
            std::fs::create_dir_all(dir).map_err(|e| format!("덤프 폴더 생성 실패: {e}"))?;
        }
        let step_hint = screen.scroll_step_px(&monitor);
        let mut stitcher = ScrollStitcher::with_step_hint(w, h, step_hint);
        let mut frame_idx = 0u32;
        let mut steps = 0u32;
        let mut skipped = false;
        let mut skips = 0u8;
        let reason = loop {
            let cur = screen.cursor();
            if cur.x.abs_diff(placed.x) > SCROLL_CURSOR_SLOP || cur.y.abs_diff(placed.y) > SCROLL_CURSOR_SLOP {
                let r = "cursor_moved".to_string();
                println!("step={steps} offset=- top_trim=0 bottom_trim=0 height={} skipped={skipped} reason={r}", stitcher.height());
                break r;
            }
            let pixels = match screen.capture_region(&monitor, args.rect) {
                Ok(px) => px,
                Err(e) => {
                    let r = format!("capture_error({e})");
                    println!("step={steps} offset=- top_trim=0 bottom_trim=0 height={} skipped={skipped} reason={r}", stitcher.height());
                    break r;
                }
            };
            if let Some(dir) = &args.dump_dir {
                let path = dir.join(format!("frame-{frame_idx}-{w}x{h}.bgra"));
                std::fs::write(&path, &pixels).map_err(|e| format!("덤프 저장 실패: {e}"))?;
                frame_idx += 1;
            }
            match stitcher.push_frame(pixels, skipped) {
                ScrollFrameOutcome::Initial { height } => {
                    println!("step={steps} offset=0 top_trim=0 bottom_trim=0 height={height} skipped=false reason=initial");
                }
                ScrollFrameOutcome::Stitched { matched, height } => {
                    println!(
                        "step={steps} offset={} top_trim={} bottom_trim={} height={height} skipped={skipped} reason=stitched",
                        matched.offset, matched.top_trim, matched.bottom_trim
                    );
                }
                ScrollFrameOutcome::Unchanged { skipped: was_skip, unchanged } => {
                    println!(
                        "step={steps} offset=0 top_trim=0 bottom_trim=0 height={} skipped={was_skip} reason=unchanged({unchanged})",
                        stitcher.height()
                    );
                }
                ScrollFrameOutcome::ReachedBottom => {
                    let r = "reached_bottom".to_string();
                    println!("step={steps} offset=0 top_trim=0 bottom_trim=0 height={} skipped={skipped} reason={r}", stitcher.height());
                    break r;
                }
                ScrollFrameOutcome::HitLimit => {
                    let r = "hit_limit".to_string();
                    println!("step={steps} offset=- top_trim=0 bottom_trim=0 height={} skipped={skipped} reason={r}", stitcher.height());
                    break r;
                }
                ScrollFrameOutcome::NoMatch => {
                    let r = "no_match".to_string();
                    println!("step={steps} offset=- top_trim=0 bottom_trim=0 height={} skipped={skipped} reason={r}", stitcher.height());
                    break r;
                }
            }
            if steps >= args.max_steps {
                break "max_steps".to_string();
            }
            match screen.scroll_down() {
                Ok(true) => {
                    steps += 1;
                    skipped = false;
                    skips = 0;
                }
                Ok(false) => {
                    skipped = true;
                    skips += 1;
                    if skips >= MAX_SCROLL_SKIPS {
                        break "max_skips".to_string();
                    }
                }
                Err(e) => {
                    break format!("scroll_error({e})");
                }
            }
            std::thread::sleep(Duration::from_millis(args.settle_ms));
        };

        let final_h = stitcher.height();
        let bgra = stitcher.into_image();
        if final_h == 0 || bgra.is_empty() {
            return Err(format!("저장할 이미지가 없습니다 (reason={reason})"));
        }
        save_bgra_png(&args.out, w, final_h, &bgra)?;
        println!("saved={} size={w}x{final_h} steps={steps} reason={reason}", args.out.display());
        Ok(())
    }
}
