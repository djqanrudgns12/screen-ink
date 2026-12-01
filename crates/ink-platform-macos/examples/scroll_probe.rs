//! macOS 스크롤 캡처 실기 검증 도구.
//!
//! 서비스(`InkService`)와 동일한 `MacScreen` · `ScrollStitcher` · `vertical_scroll_match` 규칙으로
//! 지정한 물리 픽셀 사각형을 세로 스크롤하며 이어 붙이고, 단계별 오프셋·누적 높이·종료 사유를
//! 표준 출력에 한 줄씩 찍은 뒤 결과 PNG를 저장한다.
//!
//! 빌드:
//! ```sh
//! CARGO_TARGET_DIR=/Users/bodyking/Desktop/Architecture/screen-ink/target \
//!   cargo build -p ink-platform-macos --example scroll_probe
//! ```
//!
//! 사용법(TextEdit 등 긴 문서를 열어 두고 실행 — 화면 커서를 움직이므로 주의):
//! ```sh
//! /Users/bodyking/Desktop/Architecture/screen-ink/target/debug/examples/scroll_probe \
//!   --rect 200,200,720,900 \
//!   --out /tmp/scroll_probe.png \
//!   --max-steps 20 \
//!   --settle-ms 350 \
//!   --delay-ms 1500
//! ```
//!
//! 인자:
//! - `--rect x,y,w,h`     : 캡처할 가상 화면 물리 px 사각형(필수)
//! - `--out <png 경로>`   : 저장할 PNG 파일 경로(필수)
//! - `--max-steps N`      : 최대 휠 단계 수(기본 `MAX_SCROLL_STEPS` = 80)
//! - `--settle-ms ms`     : 휠 뒤 대기 시간 ms(기본 `SCROLL_SETTLE_MS` = 350)
//! - `--delay-ms ms`      : 시작 전 대기 시간 ms(기본 0 — 창 전환 여유용)
//! - `--dump-dir <폴더>`  : 지정 시 단계마다 원본 프레임을 `frame-<k>-<w>x<h>.bgra`로 저장(선택)

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    if let Err(e) = mac::run() {
        eprintln!("scroll_probe 오류: {e}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use ink_app::{
        MonitorProbe, ScreenSource, ScrollFrameOutcome, ScrollStitcher, MAX_SCROLL_SKIPS, MAX_SCROLL_STEPS, MIN_SCROLL_H_PT, MIN_SCROLL_W_PT,
        SCROLL_CURSOR_SLOP, SCROLL_SETTLE_MS,
    };
    use ink_domain::geometry::{PhysPoint, PhysRect};
    use ink_platform_macos::coords::Space;
    use ink_platform_macos::{display, MacScreen};
    use objc2::AnyThread;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_core_foundation::{CFData, CFRetained};
    use objc2_core_graphics::CGImage;
    use objc2_foundation::NSDictionary;
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::time::Duration;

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
        space: Space,
        center: PhysPoint,
        original: PhysPoint,
    }

    impl Drop for CursorGuard {
        fn drop(&mut self) {
            let cur = display::cursor(&self.space);
            if cur.x.abs_diff(self.center.x) <= SCROLL_CURSOR_SLOP && cur.y.abs_diff(self.center.y) <= SCROLL_CURSOR_SLOP {
                display::set_cursor(&self.space, self.original);
            }
        }
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut c_void;
        fn CGColorSpaceRelease(space: *mut c_void);
        fn CGImageCreate(
            w: usize,
            h: usize,
            bpc: usize,
            bpp: usize,
            bpr: usize,
            space: *const c_void,
            info: u32,
            provider: *const c_void,
            decode: *const f64,
            interpolate: bool,
            intent: i32,
        ) -> *mut c_void;
        fn CGDataProviderCreateWithCFData(data: *const c_void) -> *mut c_void;
        fn CGDataProviderRelease(p: *mut c_void);
        static kCGColorSpaceSRGB: *const c_void;
    }

    fn save_bgra_png(path: &PathBuf, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        const BGRA_SKIP: u32 = (2 << 12) | 6;
        let data = CFData::from_bytes(bgra);
        // SAFETY: CFData·CGDataProvider·CGImage 생명주기를 즉시 소유권으로 감싼다.
        let cg: CFRetained<CGImage> = unsafe {
            let provider = CGDataProviderCreateWithCFData((&*data as *const CFData).cast());
            if provider.is_null() {
                return Err("CGDataProviderCreateWithCFData 실패".into());
            }
            let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            let raw = CGImageCreate(
                w as usize,
                h as usize,
                8,
                32,
                w as usize * 4,
                cs,
                BGRA_SKIP,
                provider,
                std::ptr::null(),
                false,
                0,
            );
            CGColorSpaceRelease(cs);
            CGDataProviderRelease(provider);
            let nn = std::ptr::NonNull::new(raw.cast::<CGImage>()).ok_or("CGImageCreate 실패")?;
            CFRetained::from_raw(nn)
        };
        let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg);
        let props = NSDictionary::new();
        // SAFETY: 빈 속성 사전으로 PNG 표현을 만든다.
        let png_data = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props) }
            .ok_or("PNG 인코딩 실패")?;
        std::fs::write(path, png_data.to_vec()).map_err(|e| format!("PNG 저장 실패: {e}"))
    }

    pub fn run() -> Result<(), String> {
        let args = parse_args()?;
        if args.delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(args.delay_ms));
        }

        let mut screen = MacScreen;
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

        let space = ink_platform_macos::space();
        let original = screen.cursor();
        screen.set_cursor(center);
        let placed = screen.cursor();
        let _guard = CursorGuard { space, center: placed, original };
        if !args.rect.contains(placed) {
            return Err("커서를 영역 안으로 옮기지 못했습니다".into());
        }

        std::thread::sleep(Duration::from_millis(args.settle_ms));
        screen.prepare_scroll_target()?;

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
