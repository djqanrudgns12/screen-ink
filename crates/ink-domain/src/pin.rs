//! 캡처 핀(R-CAP-29) 및 클립보드 붙이기(pin · pinToggle) 순수 계산 —
//! 휠 확대 단계·논리 기준 창 자리·투명도·클립보드 색상/글자 분류·초기 배치·캐스케이드·화면 밖 구조·7종 테마 선택기.

use crate::geometry::{LogicalPoint, LogicalRect, MonitorLayout, PhysPoint, PhysRect};
use serde::{Deserialize, Serialize};

/// 사용자 확정 7종 맥 감성 붙이기 테마(`01, 02, 03, 05, 06, 07, 10`).
pub const PIN_THEMES: [&str; 7] = [
    "frosted-tahoe",
    "obsidian-glass",
    "butter-note",
    "mist-slate",
    "studio-window",
    "sage-botanical",
    "lavender-mist",
];
pub const DEFAULT_PIN_THEME: &str = "frosted-tahoe";
pub const DEFAULT_PIN_MIX_POOL: [&str; 4] = ["frosted-tahoe", "butter-note", "sage-botanical", "lavender-mist"];
pub const PIN_THEME_MODES: [&str; 4] = ["single", "mix-sequential", "mix-random", "by-kind"];
pub const PIN_IMAGE_FRAMES: [&str; 3] = ["auto", "theme", "none"];

/// 확대 단계(%) — 10~100은 10씩, 100~400은 25씩(Snipaste·이미지 보기 습관).
pub const ZOOM_LEVELS: [u32; 22] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 125, 150, 175, 200, 225, 250, 275, 300, 325, 350, 375, 400];
/// 투명도(%) 단계: 20~100, 10씩.
pub const OPACITY_MIN: u32 = 20;
pub const OPACITY_MAX: u32 = 100;

/// 전역/캡처 핀 총 개수 상한.
pub const MAX_PINS: usize = 20;
/// 단일 이미지 핀 최대 가로/세로 픽셀.
pub const MAX_PIN_DIM: u32 = 16_384;
/// 단일 이미지 핀 최대 총 픽셀(36MP).
pub const MAX_PIN_PIXELS: u64 = 36_000_000;
/// 모든 열린 이미지 핀 합산 픽셀 예산(BGRA 기준 ≈ 192 MiB).
pub const MAX_TOTAL_PIN_PIXELS: u64 = 48_000_000;
/// 압축 클립보드 이미지/로컬 이미지 파일 원시 바이트 상한(64 MiB).
pub const MAX_COMPRESSED_CLIPBOARD_BYTES: usize = 64 * 1024 * 1024;
/// 비압축 클립보드 이미지(TIFF/DIB) 원시 바이트 상한(160 MiB).
pub const MAX_UNCOMPRESSED_CLIPBOARD_BYTES: usize = 160 * 1024 * 1024;
/// 클립보드 텍스트 읽기 상한(64 KiB).
pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 64 * 1024;
/// 텍스트 핀 화면 표시 문자 수 상한.
pub const MAX_PIN_TEXT_DISPLAY_CHARS: usize = 16_000;
/// 텍스트 핀 화면 표시 줄 수 상한.
pub const MAX_PIN_TEXT_DISPLAY_LINES: usize = 200;
/// 초소형 이미지도 클릭·드래그 가능하도록 보장하는 최소 창 논리 크기(pt).
pub const MIN_PIN_FRAME_PT: f64 = 36.0;
/// 색상 카드 핀 고정 논리 크기(pt).
pub const COLOR_CARD_LOGICAL: (f64, f64) = (240.0, 124.0);
/// 색상 카드 사용자 리사이즈 최소·최대 논리 크기(pt).
pub const COLOR_USER_MIN_LOGICAL: (f64, f64) = (180.0, 96.0);
pub const COLOR_USER_MAX_LOGICAL: (f64, f64) = (480.0, 248.0);
/// 이미지 사용자 리사이즈 최소 논리 크기(pt).
pub const IMAGE_USER_MIN_LOGICAL: (f64, f64) = (48.0, 48.0);
/// 텍스트 카드 사용자 리사이즈 최소 논리 크기(pt).
pub const TEXT_USER_MIN_LOGICAL: (f64, f64) = (180.0, 72.0);
/// 100% 원본 크기 자석 스냅 허용 오차(pt).
pub const SNAP_100_TOLERANCE_PT: f64 = 5.0;
/// 텍스트 카드 핀 초기 측정 최소·최대 논리 크기(pt).
pub const TEXT_CARD_MIN_LOGICAL: (f64, f64) = (120.0, 44.0);
pub const TEXT_CARD_MAX_LOGICAL: (f64, f64) = (480.0, 420.0);

/// 8방향 리사이즈 핸들 방향.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResizeDir {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

impl ResizeDir {
    pub fn is_corner(self) -> bool {
        matches!(self, Self::NE | Self::NW | Self::SE | Self::SW)
    }

    pub fn is_edge(self) -> bool {
        !self.is_corner()
    }

    pub fn has_west(self) -> bool {
        matches!(self, Self::W | Self::NW | Self::SW)
    }

    pub fn has_east(self) -> bool {
        matches!(self, Self::E | Self::NE | Self::SE)
    }

    pub fn has_north(self) -> bool {
        matches!(self, Self::N | Self::NW | Self::NE)
    }

    pub fn has_south(self) -> bool {
        matches!(self, Self::S | Self::SW | Self::SE)
    }
}

/// 핀 테두리·타이틀 바 여백(논리 pt) — 프레임 있는 이미지의 내부 이미지 비율 계산용.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinChromeInsets {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl PinChromeInsets {
    pub fn horiz(self) -> f64 {
        self.left.max(0.0) + self.right.max(0.0)
    }

    pub fn vert(self) -> f64 {
        self.top.max(0.0) + self.bottom.max(0.0)
    }
}

/// 8방향 드래그 리사이즈 세션 스냅숏.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeSessionInput {
    pub kind: PinContentKind,
    pub dir: ResizeDir,
    pub start_rect: LogicalRect,
    /// 100% 기준 원본 논리 크기(외곽 창 기준).
    pub natural_size: (f64, f64),
    pub work_rect: LogicalRect,
    pub insets: PinChromeInsets,
    pub min_size: (f64, f64),
    pub max_size: (f64, f64),
}

/// 8방향 드래그 리사이즈 계산 결과.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinResizeResult {
    pub rect: LogicalRect,
    pub snapped_100: bool,
    pub aspect_free: bool,
    pub scale_pct: u32,
    pub content_size: (f64, f64),
}

/// 8방향 드래그 리사이즈 순수 계산.
/// - 이미지/색상: 기본 비율 고정(코너=지배 축, 변=대칭), `shift_free=true`일 때만 자유 비율.
/// - 이미지 `!shift_free`: 100% 원본 크기 ±5pt 자석 스냅.
/// - 텍스트: 변=영역 상자 자유 리사이즈, 코너=기본 비율 고정(`shift_free` 시 상자만 자유 리사이즈).
pub fn compute_pin_resize(input: &ResizeSessionInput, dx: f64, dy: f64, shift_free: bool) -> PinResizeResult {
    let start = input.start_rect;
    let work = input.work_rect;
    let ins = input.insets;
    let h_ins = ins.horiz();
    let v_ins = ins.vert();

    let start_w = start.w.max(1.0);
    let start_h = start.h.max(1.0);
    let start_inner_w = (start_w - h_ins).max(1.0);
    let start_inner_h = (start_h - v_ins).max(1.0);

    let min_outer_w = input.min_size.0.max(h_ins + 1.0);
    let min_outer_h = input.min_size.1.max(v_ins + 1.0);
    let max_outer_w = input.max_size.0.min(work.w.max(min_outer_w)).max(min_outer_w);
    let max_outer_h = input.max_size.1.min(work.h.max(min_outer_h)).max(min_outer_h);

    let min_inner_w = (min_outer_w - h_ins).max(1.0);
    let min_inner_h = (min_outer_h - v_ins).max(1.0);

    let lock_aspect = match input.kind {
        PinContentKind::Image | PinContentKind::Color => !shift_free,
        PinContentKind::Text => input.dir.is_corner() && !shift_free,
    };

    let raw_dw = if input.dir.has_west() {
        -dx
    } else if input.dir.has_east() {
        dx
    } else {
        0.0
    };
    let raw_dh = if input.dir.has_north() {
        -dy
    } else if input.dir.has_south() {
        dy
    } else {
        0.0
    };

    let start_right = start.x + start_w;
    let start_bottom = start.y + start_h;
    let start_cx = start.x + start_w / 2.0;
    let start_cy = start.y + start_h / 2.0;

    let mut snapped_100 = false;
    let (out_w, out_h) = if lock_aspect {
        let sx_raw = (start_inner_w + raw_dw) / start_inner_w;
        let sy_raw = (start_inner_h + raw_dh) / start_inner_h;
        let s_raw = if input.dir.is_corner() {
            if (sx_raw - 1.0).abs() >= (sy_raw - 1.0).abs() {
                sx_raw
            } else {
                sy_raw
            }
        } else if input.dir.has_west() || input.dir.has_east() {
            sx_raw
        } else {
            sy_raw
        };

        let mut dir_max_w = max_outer_w;
        if input.dir.has_west() {
            dir_max_w = dir_max_w.min((start_right - work.x).max(min_outer_w));
        } else if input.dir.has_east() {
            dir_max_w = dir_max_w.min((work.x + work.w - start.x).max(min_outer_w));
        }
        let mut dir_max_h = max_outer_h;
        if input.dir.has_north() {
            dir_max_h = dir_max_h.min((start_bottom - work.y).max(min_outer_h));
        } else if input.dir.has_south() {
            dir_max_h = dir_max_h.min((work.y + work.h - start.y).max(min_outer_h));
        }

        let s_min = (min_inner_w / start_inner_w).max(min_inner_h / start_inner_h);
        let s_max = (((dir_max_w - h_ins).max(1.0) / start_inner_w)
            .min((dir_max_h - v_ins).max(1.0) / start_inner_h))
        .max(s_min);
        let s = s_raw.clamp(s_min, s_max);

        let mut cand_w = (start_inner_w * s + h_ins).clamp(min_outer_w, dir_max_w);
        let mut cand_h = (start_inner_h * s + v_ins).clamp(min_outer_h, dir_max_h);

        if input.kind == PinContentKind::Image {
            let nat_w = input.natural_size.0.max(1.0);
            let nat_h = input.natural_size.1.max(1.0);
            let start_ratio = start_inner_w / start_inner_h;
            let nat_inner_w = (nat_w - h_ins).max(1.0);
            let nat_inner_h = (nat_h - v_ins).max(1.0);
            let nat_ratio = nat_inner_w / nat_inner_h;
            if (start_ratio - nat_ratio).abs() <= 0.03
                && nat_w >= min_outer_w
                && nat_w <= dir_max_w
                && nat_h >= min_outer_h
                && nat_h <= dir_max_h
                && (cand_w - nat_w).abs() <= SNAP_100_TOLERANCE_PT
                && (cand_h - nat_h).abs() <= SNAP_100_TOLERANCE_PT
            {
                cand_w = nat_w;
                cand_h = nat_h;
                snapped_100 = true;
            }
        }
        (cand_w.round(), cand_h.round())
    } else {
        let dir_max_w = if input.dir.has_west() {
            max_outer_w.min((start_right - work.x).max(min_outer_w))
        } else if input.dir.has_east() {
            max_outer_w.min((work.x + work.w - start.x).max(min_outer_w))
        } else {
            max_outer_w
        };
        let dir_max_h = if input.dir.has_north() {
            max_outer_h.min((start_bottom - work.y).max(min_outer_h))
        } else if input.dir.has_south() {
            max_outer_h.min((work.y + work.h - start.y).max(min_outer_h))
        } else {
            max_outer_h
        };
        let cand_w = if input.dir.has_west() || input.dir.has_east() {
            (start_w + raw_dw).clamp(min_outer_w, dir_max_w).round()
        } else {
            start_w.round()
        };
        let cand_h = if input.dir.has_north() || input.dir.has_south() {
            (start_h + raw_dh).clamp(min_outer_h, dir_max_h).round()
        } else {
            start_h.round()
        };
        (cand_w, cand_h)
    };

    let raw_x = if input.dir.has_west() {
        start_right - out_w
    } else if input.dir.has_east() {
        start.x
    } else {
        start_cx - out_w / 2.0
    };
    let raw_y = if input.dir.has_north() {
        start_bottom - out_h
    } else if input.dir.has_south() {
        start.y
    } else {
        start_cy - out_h / 2.0
    };

    let max_x = (work.x + work.w - out_w).max(work.x);
    let max_y = (work.y + work.h - out_h).max(work.y);
    let x = raw_x.clamp(work.x, max_x).round();
    let y = raw_y.clamp(work.y, max_y).round();

    let content_w = (out_w - h_ins).max(1.0);
    let content_h = (out_h - v_ins).max(1.0);
    let nat_inner_w = (input.natural_size.0 - h_ins).max(1.0);
    let nat_inner_h = (input.natural_size.1 - v_ins).max(1.0);
    let scale_pct = if snapped_100 {
        100
    } else {
        (((content_w / nat_inner_w) + (content_h / nat_inner_h)) * 50.0)
            .round()
            .clamp(5.0, 2000.0) as u32
    };

    PinResizeResult {
        rect: LogicalRect { x, y, w: out_w, h: out_h },
        snapped_100,
        aspect_free: !(lock_aspect || (input.kind == PinContentKind::Text && input.dir.is_edge())),
        scale_pct,
        content_size: (content_w, content_h),
    }
}

/// 외부 서식 팝업(`ink-pinbar`) 배치 방향.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolbarSide {
    Below,
    Above,
    Right,
    Left,
    BottomEdgeDocked,
}

/// 서브 팝오버(글꼴/색상/형광펜/더보기) 확장 방향.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubPopoverDir {
    Down,
    Up,
}

/// 외부 플로팅 서식 팝업 배치 입력(논리 pt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarPlacementInput {
    pub card_rect: LogicalRect,
    pub anchor_rect: Option<LogicalRect>,
    pub work_rect: LogicalRect,
    pub bar_size: (f64, f64),
    pub sub_size: Option<(f64, f64)>,
    pub gap: f64,
    pub pad: f64,
    pub sub_gap: f64,
    pub preferred_side: Option<ToolbarSide>,
    pub manual_offset: Option<(f64, f64)>,
}

/// 외부 플로팅 서식 팝업 배치 결과(논리 pt).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolbarPlacement {
    pub window_rect: LogicalRect,
    pub bar_offset: (f64, f64),
    pub sub_offset: Option<(f64, f64)>,
    pub side: ToolbarSide,
    pub sub_dir: SubPopoverDir,
}

/// 외부 서식 팝업(`ink-pinbar`) 4단계 자동 배치(Below → Above → Right → Left → BottomEdgeDocked).
/// 노트 카드 본문을 가리지 않고 화면 작업 영역 안에 머물며, 서브 팝오버가 열려도 메인 바 위치가 튀지 않는다.
pub fn place_pin_toolbar(input: &ToolbarPlacementInput) -> ToolbarPlacement {
    const EDGE: f64 = 8.0;
    let card = input.card_rect;
    let work = input.work_rect;
    let (bar_w, bar_h) = (input.bar_size.0.max(120.0), input.bar_size.1.max(32.0));
    let sub = input.sub_size.map(|(w, h)| (w.max(80.0), h.max(40.0)));
    let pad = input.pad.max(0.0);
    let gap = input.gap.max(2.0);
    let sub_gap = input.sub_gap.max(2.0);

    let usable_left = work.x + EDGE;
    let usable_top = work.y + EDGE;
    let usable_right = (work.x + work.w - EDGE).max(usable_left + bar_w);
    let usable_bottom = (work.y + work.h - EDGE).max(usable_top + bar_h);

    let anchor_cx = input
        .anchor_rect
        .map_or(card.x + card.w / 2.0, |a| a.x + a.w / 2.0);
    let anchor_cy = input
        .anchor_rect
        .map_or(card.y + card.h / 2.0, |a| a.y + a.h / 2.0);

    let clamp_x = |cx: f64, w: f64| cx - w / 2.0;
    let clamp_to_usable_x = |x: f64, w: f64| -> f64 {
        let max_x = (usable_right - w).max(usable_left);
        x.clamp(usable_left, max_x)
    };
    let clamp_to_usable_y = |y: f64, h: f64| -> f64 {
        let max_y = (usable_bottom - h).max(usable_top);
        y.clamp(usable_top, max_y)
    };

    let extra_h = sub.map_or(0.0, |(_, sh)| sh + sub_gap);
    let max_w = sub.map_or(bar_w, |(sw, _)| bar_w.max(sw));

    let fits_below = card.y + card.h + gap + bar_h + extra_h <= usable_bottom + 0.5;
    let fits_above = card.y - gap - bar_h - extra_h >= usable_top - 0.5;
    let fits_right = card.x + card.w + gap + max_w <= usable_right + 0.5;
    let fits_left = card.x - gap - max_w >= usable_left - 0.5;

    let (side, sub_dir, bar_x, bar_y) = if let Some((ox, oy)) = input.manual_offset {
        let bx = clamp_to_usable_x(card.x + ox, bar_w);
        let by = clamp_to_usable_y(card.y + oy, bar_h);
        let dir = if by + bar_h + extra_h <= usable_bottom + 0.5 || by - extra_h < usable_top {
            SubPopoverDir::Down
        } else {
            SubPopoverDir::Up
        };
        (ToolbarSide::Below, dir, bx, by)
    } else {
        let chosen = match input.preferred_side {
            Some(ToolbarSide::Below) if fits_below => ToolbarSide::Below,
            Some(ToolbarSide::Above) if fits_above => ToolbarSide::Above,
            Some(ToolbarSide::Right) if fits_right => ToolbarSide::Right,
            Some(ToolbarSide::Left) if fits_left => ToolbarSide::Left,
            _ if fits_below => ToolbarSide::Below,
            _ if fits_above => ToolbarSide::Above,
            _ if fits_right => ToolbarSide::Right,
            _ if fits_left => ToolbarSide::Left,
            _ => ToolbarSide::BottomEdgeDocked,
        };

        match chosen {
            ToolbarSide::Below => (
                ToolbarSide::Below,
                SubPopoverDir::Down,
                clamp_to_usable_x(clamp_x(anchor_cx, bar_w), bar_w),
                card.y + card.h + gap,
            ),
            ToolbarSide::Above => (
                ToolbarSide::Above,
                SubPopoverDir::Up,
                clamp_to_usable_x(clamp_x(anchor_cx, bar_w), bar_w),
                card.y - gap - bar_h,
            ),
            ToolbarSide::Right => {
                let bx = card.x + card.w + gap;
                let by = clamp_to_usable_y(anchor_cy - bar_h / 2.0, bar_h);
                let dir = if by + bar_h + extra_h <= usable_bottom + 0.5 || by - extra_h < usable_top {
                    SubPopoverDir::Down
                } else {
                    SubPopoverDir::Up
                };
                (ToolbarSide::Right, dir, bx, by)
            }
            ToolbarSide::Left => {
                let bx = card.x - gap - bar_w;
                let by = clamp_to_usable_y(anchor_cy - bar_h / 2.0, bar_h);
                let dir = if by + bar_h + extra_h <= usable_bottom + 0.5 || by - extra_h < usable_top {
                    SubPopoverDir::Down
                } else {
                    SubPopoverDir::Up
                };
                (ToolbarSide::Left, dir, bx, by)
            }
            ToolbarSide::BottomEdgeDocked => (
                ToolbarSide::BottomEdgeDocked,
                SubPopoverDir::Up,
                clamp_to_usable_x(clamp_x(anchor_cx, bar_w), bar_w),
                (usable_bottom - bar_h).max(usable_top),
            ),
        }
    };

    let sub_rect = sub.map(|(sw, sh)| {
        let sx = match side {
            ToolbarSide::Right => {
                let centered = bar_x + bar_w / 2.0 - sw / 2.0;
                let min_sx = card.x + card.w + gap;
                centered.clamp(min_sx, (usable_right - sw).max(min_sx))
            }
            ToolbarSide::Left => {
                let centered = bar_x + bar_w / 2.0 - sw / 2.0;
                let max_sx = (card.x - gap - sw).max(usable_left);
                centered.clamp(usable_left, max_sx)
            }
            _ => clamp_to_usable_x(bar_x + bar_w / 2.0 - sw / 2.0, sw),
        };
        let sy = match sub_dir {
            SubPopoverDir::Down => bar_y + bar_h + sub_gap,
            SubPopoverDir::Up => bar_y - sub_gap - sh,
        };
        LogicalRect { x: sx, y: sy, w: sw, h: sh }
    });

    let (vx, vy, vr, vb) = if let Some(sr) = sub_rect {
        (
            bar_x.min(sr.x),
            bar_y.min(sr.y),
            (bar_x + bar_w).max(sr.x + sr.w),
            (bar_y + bar_h).max(sr.y + sr.h),
        )
    } else {
        (bar_x, bar_y, bar_x + bar_w, bar_y + bar_h)
    };

    let window_rect = LogicalRect {
        x: (vx - pad).round(),
        y: (vy - pad).round(),
        w: (vr - vx + pad * 2.0).ceil(),
        h: (vb - vy + pad * 2.0).ceil(),
    };
    let bar_offset = (bar_x - window_rect.x, bar_y - window_rect.y);
    let sub_offset = sub_rect.map(|sr| (sr.x - window_rect.x, sr.y - window_rect.y));

    ToolbarPlacement {
        window_rect,
        bar_offset,
        sub_offset,
        side,
        sub_dir,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinContentKind {
    Image,
    Color,
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinStylePrefs {
    pub mode: String,
    pub theme: String,
    pub mix_pool: Vec<String>,
    pub kind_text: String,
    pub kind_image: String,
    pub kind_color: String,
    pub image_frame: String,
}

impl Default for PinStylePrefs {
    fn default() -> Self {
        Self {
            mode: "single".into(),
            theme: DEFAULT_PIN_THEME.into(),
            mix_pool: DEFAULT_PIN_MIX_POOL.iter().map(|s| (*s).to_string()).collect(),
            kind_text: "butter-note".into(),
            kind_image: "studio-window".into(),
            kind_color: DEFAULT_PIN_THEME.into(),
            image_frame: "auto".into(),
        }
    }
}

pub fn is_valid_pin_theme(id: &str) -> bool {
    PIN_THEMES.contains(&id)
}

pub fn normalize_pin_theme(id: &str) -> &'static str {
    PIN_THEMES.iter().copied().find(|&t| t == id).unwrap_or(DEFAULT_PIN_THEME)
}

impl PinStylePrefs {
    pub fn from_get<'a>(mut get: impl FnMut(&str) -> Option<&'a serde_json::Value>) -> Self {
        let mut prefs = Self::default();
        if let Some(m) = get("pin.themeMode").and_then(|v| v.as_str()) {
            if PIN_THEME_MODES.contains(&m) {
                prefs.mode = m.to_string();
            }
        }
        if let Some(t) = get("pin.theme").and_then(|v| v.as_str()) {
            prefs.theme = normalize_pin_theme(t).to_string();
        }
        if let Some(arr) = get("pin.mixPool").and_then(|v| v.as_array()) {
            let mut pool = Vec::new();
            for v in arr {
                if let Some(s) = v.as_str() {
                    if is_valid_pin_theme(s) && !pool.iter().any(|x| x == s) {
                        pool.push(s.to_string());
                    }
                }
            }
            if !pool.is_empty() {
                prefs.mix_pool = pool;
            } else {
                prefs.mix_pool = vec![prefs.theme.clone()];
            }
        }
        if let Some(obj) = get("pin.kindThemes").and_then(|v| v.as_object()) {
            if let Some(t) = obj.get("text").and_then(|v| v.as_str()) {
                prefs.kind_text = normalize_pin_theme(t).to_string();
            }
            if let Some(i) = obj.get("image").and_then(|v| v.as_str()) {
                prefs.kind_image = normalize_pin_theme(i).to_string();
            }
            if let Some(c) = obj.get("color").and_then(|v| v.as_str()) {
                prefs.kind_color = normalize_pin_theme(c).to_string();
            }
        }
        if let Some(f) = get("pin.imageFrame").and_then(|v| v.as_str()) {
            if PIN_IMAGE_FRAMES.contains(&f) {
                prefs.image_frame = f.to_string();
            }
        }
        prefs
    }

    pub fn effective_pool(&self) -> Vec<String> {
        let mut pool: Vec<String> = self
            .mix_pool
            .iter()
            .filter(|s| is_valid_pin_theme(s))
            .cloned()
            .collect();
        if pool.is_empty() {
            pool.push(normalize_pin_theme(&self.theme).to_string());
        }
        pool
    }

    pub fn theme_for_kind(&self, kind: PinContentKind) -> &'static str {
        match kind {
            PinContentKind::Text => normalize_pin_theme(&self.kind_text),
            PinContentKind::Image => normalize_pin_theme(&self.kind_image),
            PinContentKind::Color => normalize_pin_theme(&self.kind_color),
        }
    }
}

/// 붙인 항목 테마 배정기: 단일 · 순차 혼합 · 랜덤 혼합(직전 연속 중복 방지) · 종류별 맞춤.
#[derive(Clone, Debug)]
pub struct PinThemePicker {
    next_seq: usize,
    last_theme: Option<String>,
    rng_state: u64,
}

impl Default for PinThemePicker {
    fn default() -> Self {
        Self {
            next_seq: 0,
            last_theme: None,
            rng_state: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl PinThemePicker {
    fn next_u64(&mut self) -> u64 {
        let mut x = if self.rng_state == 0 { 0x9E37_79B9_7F4A_7C15 } else { self.rng_state };
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    pub fn pick(&mut self, prefs: &PinStylePrefs, kind: PinContentKind) -> String {
        let chosen = match prefs.mode.as_str() {
            "by-kind" => prefs.theme_for_kind(kind).to_string(),
            "mix-sequential" => {
                let pool = prefs.effective_pool();
                let idx = self.next_seq % pool.len();
                self.next_seq = self.next_seq.wrapping_add(1);
                pool[idx].clone()
            }
            "mix-random" => {
                let pool = prefs.effective_pool();
                if pool.len() <= 1 {
                    pool[0].clone()
                } else {
                    let candidates: Vec<&String> = match self.last_theme.as_deref() {
                        Some(prev) => {
                            let filtered: Vec<&String> = pool.iter().filter(|t| t.as_str() != prev).collect();
                            if filtered.is_empty() {
                                pool.iter().collect()
                            } else {
                                filtered
                            }
                        }
                        None => pool.iter().collect(),
                    };
                    let idx = (self.next_u64() as usize) % candidates.len();
                    candidates[idx].clone()
                }
            }
            _ => normalize_pin_theme(&prefs.theme).to_string(),
        };
        self.last_theme = Some(chosen.clone());
        chosen
    }

    pub fn reconcile_open(&mut self, current: &str, prefs: &PinStylePrefs, kind: PinContentKind) -> String {
        match prefs.mode.as_str() {
            "single" => normalize_pin_theme(&prefs.theme).to_string(),
            "by-kind" => prefs.theme_for_kind(kind).to_string(),
            "mix-sequential" | "mix-random" => {
                let pool = prefs.effective_pool();
                if pool.iter().any(|t| t == current) {
                    current.to_string()
                } else {
                    self.pick(prefs, kind)
                }
            }
            _ => normalize_pin_theme(&prefs.theme).to_string(),
        }
    }
}
/// 겹침 판정 반경 및 캐스케이드 이동량(pt).
const CASCADE_TOLERANCE_PT: f64 = 8.0;
const CASCADE_STEP_PT: f64 = 24.0;
const CASCADE_MAX_STEPS: usize = 16;
/// 화면 내 잔존으로 판정하는 최소 교집합 폭/높이(pt).
const RESCUE_MIN_VISIBLE_PT: f64 = 32.0;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    pub hex: String,
    pub rgb: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassifiedText {
    Empty,
    Color(ParsedColor),
    Text {
        full: String,
        display: String,
        truncated_lines: u32,
        truncated_chars: bool,
    },
}

/// 휠 한 칸: `dy < 0`(위) = 크게, `dy > 0`(아래) = 작게. 단계 밖 값이면 가장 가까운 단계부터.
pub fn next_zoom(zoom: u32, dy: i32) -> u32 {
    if dy == 0 {
        return zoom;
    }
    let i = ZOOM_LEVELS.iter().position(|&z| z >= zoom).unwrap_or(ZOOM_LEVELS.len() - 1);
    let on_level = ZOOM_LEVELS[i] == zoom;
    let j = match (dy < 0, on_level) {
        (true, true) => (i + 1).min(ZOOM_LEVELS.len() - 1),
        (true, false) => i,
        // 아래: 단계 위든 사이든 한 단계 아래로
        (false, _) => i.saturating_sub(1),
    };
    ZOOM_LEVELS[j]
}

/// 새 배율의 창 자리: 원래 그림(`base_w`×`base_h`)에 배율을 곱하고, 창 안 비율 `anchor`(0~1, 커서 자리)를 화면에서 그대로 둔다.
pub fn zoom_rect(cur: PhysRect, base_w: u32, base_h: u32, zoom: u32, anchor: (f64, f64)) -> PhysRect {
    let w = ((base_w as f64 * zoom as f64 / 100.0).round() as i32).max(1);
    let h = ((base_h as f64 * zoom as f64 / 100.0).round() as i32).max(1);
    let (ax, ay) = (anchor.0.clamp(0.0, 1.0), anchor.1.clamp(0.0, 1.0));
    let px = cur.x as f64 + ax * cur.w as f64;
    let py = cur.y as f64 + ay * cur.h as f64;
    PhysRect::new((px - ax * w as f64).round() as i32, (py - ay * h as f64).round() as i32, w, h)
}

/// 배율에 따른 실제 콘텐츠 논리 크기(pt/DIP).
pub fn content_logical_size(base_logical: (f64, f64), zoom: u32) -> (f64, f64) {
    let z = (zoom as f64 / 100.0).max(0.01);
    ((base_logical.0 * z).max(1.0), (base_logical.1 * z).max(1.0))
}

/// 초소형 여백 틀(`MIN_PIN_FRAME_PT`)을 반영한 창 논리 크기(pt/DIP).
pub fn frame_logical_size(base_logical: (f64, f64), zoom: u32) -> (f64, f64) {
    let (cw, ch) = content_logical_size(base_logical, zoom);
    (cw.max(MIN_PIN_FRAME_PT), ch.max(MIN_PIN_FRAME_PT))
}

/// 논리 좌표 기준 확대·축소: 다른 배율 모니터로 옮겨도 논리 크기·커서 기준점이 흔들리지 않는다.
pub fn zoom_rect_logical(cur: LogicalRect, base_logical: (f64, f64), zoom: u32, anchor: (f64, f64)) -> LogicalRect {
    let (w, h) = frame_logical_size(base_logical, zoom);
    let (ax, ay) = (anchor.0.clamp(0.0, 1.0), anchor.1.clamp(0.0, 1.0));
    let px = cur.x + ax * cur.w;
    let py = cur.y + ay * cur.h;
    LogicalRect { x: px - ax * w, y: py - ay * h, w, h }
}

/// 핀 그림을 원본의 이 비율보다 작게 그릴 때는 표시용 축소본을 따로 만든다(WebView가 거대한 원본을 매 프레임
/// 다시 줄여 그리지 않게).
pub const DISPLAY_DOWNSAMPLE_RATIO: f64 = 0.65;

/// 표시 칸(물리 px) `slot`에 맞춘 핀 그림 축소본 크기. 두 축 모두 칸을 채우는 균일 배율(원본 비율 그대로)을 써서
/// 테마 틀·studio 막대가 있는 칸(`object-fit: contain`)에서도 그림이 찌그러지지 않게 한다.
/// 원본을 `DISPLAY_DOWNSAMPLE_RATIO` 이상으로 그리면 축소본이 필요 없으므로 `None`.
pub fn display_downsample_size(src: (u32, u32), slot: (u32, u32)) -> Option<(u32, u32)> {
    if src.0 == 0 || src.1 == 0 || slot.0 == 0 || slot.1 == 0 {
        return None;
    }
    let s = (slot.0 as f64 / src.0 as f64).max(slot.1 as f64 / src.1 as f64);
    if !s.is_finite() || s >= DISPLAY_DOWNSAMPLE_RATIO {
        return None;
    }
    let w = ((src.0 as f64 * s).round() as u32).clamp(1, src.0);
    let h = ((src.1 as f64 * s).round() as u32).clamp(1, src.1);
    Some((w, h))
}

/// 핀 끌어 옮기기 기준점: 끌기를 시작한 순간의 창 원점·크기·커서(같은 좌표계 — 맥은 CG 전역 포인트,
/// Windows는 물리 px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinDragAnchor {
    pub origin: (f64, f64),
    pub size: (f64, f64),
    pub cursor: (f64, f64),
}

impl PinDragAnchor {
    /// 지금 커서·창 크기에서의 창 원점. 커서가 창 안에서 잡은 자리를 비율로 지켜, 끌기 도중 배율이 다른 화면으로
    /// 넘어가 창 물리 크기가 바뀌어도 커서가 처음 잡은 자리에 그대로 있게 한다. 값이 비정상이면 `None`.
    pub fn origin_at(&self, cursor: (f64, f64), size: (f64, f64)) -> Option<(f64, f64)> {
        let finite = |p: (f64, f64)| p.0.is_finite() && p.1.is_finite();
        if !finite(cursor) || !finite(size) || !finite(self.origin) || !finite(self.size) || !finite(self.cursor) {
            return None;
        }
        let ratio = |now: f64, start: f64| if start > 0.0 && now > 0.0 { now / start } else { 1.0 };
        let grab_x = (self.cursor.0 - self.origin.0) * ratio(size.0, self.size.0);
        let grab_y = (self.cursor.1 - self.origin.1) * ratio(size.1, self.size.1);
        Some((cursor.0 - grab_x, cursor.1 - grab_y))
    }
}

/// 클립보드 이미지의 100% 기준 논리 크기(`base_logical`)와 초기 배율(10..=100)을 계산한다.
/// 10%로 줄여도 모니터 작업 영역 80%를 넘는 초거대 이미지는 `base_logical`을 비율 유지 축소해 휠 단조성을 지킨다.
pub fn normalize_clipboard_image_base(w: u32, h: u32, monitor_scale: f64, work_logical: (f64, f64)) -> ((f64, f64), u32) {
    let scale = monitor_scale.max(0.5);
    let mut base_w = (w.max(1) as f64) / scale;
    let mut base_h = (h.max(1) as f64) / scale;
    let max_init_w = (work_logical.0 * 0.80).max(MIN_PIN_FRAME_PT);
    let max_init_h = (work_logical.1 * 0.80).max(MIN_PIN_FRAME_PT);

    // 10% 배율에서도 작업 영역 80%를 넘으면 base 자체를 비율 정규화
    let min_scale_factor = (max_init_w / (base_w * 0.10)).min(max_init_h / (base_h * 0.10));
    if min_scale_factor < 1.0 {
        base_w = (base_w * min_scale_factor).max(1.0);
        base_h = (base_h * min_scale_factor).max(1.0);
    }

    let initial_zoom = ZOOM_LEVELS
        .iter()
        .copied()
        .filter(|&z| z <= 100)
        .rev()
        .find(|&z| {
            let s = z as f64 / 100.0;
            base_w * s <= max_init_w && base_h * s <= max_init_h
        })
        .unwrap_or(10);

    ((base_w, base_h), initial_zoom)
}

/// 커서 중심 배치 + 기존 보이는 핀과 겹치면 대각선 캐스케이드 + 목표 모니터 작업 영역 클램핑.
pub fn place_pin_logical(cursor_logical: LogicalPoint, size_logical: (f64, f64), work_logical: LogicalRect, existing_origins: &[LogicalPoint]) -> LogicalRect {
    let w = size_logical.0.max(1.0);
    let h = size_logical.1.max(1.0);
    let clamp_rect = |rx: f64, ry: f64| -> (f64, f64) {
        let max_x = (work_logical.x + work_logical.w - w).max(work_logical.x);
        let max_y = (work_logical.y + work_logical.h - h).max(work_logical.y);
        (rx.clamp(work_logical.x, max_x), ry.clamp(work_logical.y, max_y))
    };

    let (mut x, mut y) = clamp_rect(cursor_logical.x - w / 2.0, cursor_logical.y - h / 2.0);
    for _ in 0..CASCADE_MAX_STEPS {
        let collides = existing_origins
            .iter()
            .any(|o| (o.x - x).abs() <= CASCADE_TOLERANCE_PT && (o.y - y).abs() <= CASCADE_TOLERANCE_PT);
        if !collides {
            break;
        }
        let (nx, ny) = clamp_rect(x + CASCADE_STEP_PT, y + CASCADE_STEP_PT);
        if (nx - x).abs() < 0.5 && (ny - y).abs() < 0.5 {
            break;
        }
        x = nx;
        y = ny;
    }
    LogicalRect { x, y, w, h }
}

/// 텍스트 핀 WebView 측정 크기를 안전한 논리 범위로 제한한다.
pub fn clamp_text_fit(css_w: f64, css_h: f64, work_logical: (f64, f64)) -> Option<(f64, f64)> {
    if !css_w.is_finite() || !css_h.is_finite() || css_w <= 0.0 || css_h <= 0.0 {
        return None;
    }
    let max_w = TEXT_CARD_MAX_LOGICAL.0.min((work_logical.0 * 0.60).max(TEXT_CARD_MIN_LOGICAL.0));
    let max_h = TEXT_CARD_MAX_LOGICAL.1.min((work_logical.1 * 0.75).max(TEXT_CARD_MIN_LOGICAL.1));
    Some((
        css_w.clamp(TEXT_CARD_MIN_LOGICAL.0, max_w).ceil(),
        css_h.clamp(TEXT_CARD_MIN_LOGICAL.1, max_h).ceil(),
    ))
}

/// 모니터 분리·숨김 해제 뒤 핀 창이 모든 작업 영역 밖으로 벗어났을 때 가장 가까운 모니터 work 안으로 구조한다.
pub fn rescue_rect_to_layout(cur_phys: PhysRect, layout: &MonitorLayout) -> Option<PhysRect> {
    if layout.monitors.is_empty() || cur_phys.is_empty() {
        return None;
    }
    let still_reachable = layout.monitors.iter().any(|m| {
        let min_px = (RESCUE_MIN_VISIBLE_PT * m.scale).round() as i32;
        m.work
            .intersect(&cur_phys)
            .is_some_and(|inter| inter.w >= min_px.min(cur_phys.w) && inter.h >= min_px.min(cur_phys.h))
    });
    if still_reachable {
        return None;
    }
    let center = crate::geometry::PhysPoint { x: cur_phys.x + cur_phys.w / 2, y: cur_phys.y + cur_phys.h / 2 };
    let target = layout.nearest(center).or_else(|| layout.primary())?;
    let w = cur_phys.w.max(1);
    let h = cur_phys.h.max(1);
    let max_x = (target.work.right() - w).max(target.work.x);
    let max_y = (target.work.bottom() - h).max(target.work.y);
    let x = cur_phys.x.clamp(target.work.x, max_x);
    let y = cur_phys.y.clamp(target.work.y, max_y);
    Some(PhysRect::new(x, y, w, h))
}

/// 다중 DPI 환경에서 핀의 논리 크기·배율을 보존하며 화면 밖 이탈 또는 배율 불일치를 구조한다.
pub fn rescue_pin_to_layout(cur_phys: PhysRect, base_logical: (f64, f64), zoom: u32, layout: &MonitorLayout) -> Option<PhysRect> {
    if layout.monitors.is_empty() || cur_phys.is_empty() {
        return None;
    }
    let best_overlap = layout
        .monitors
        .iter()
        .filter_map(|m| m.work.intersect(&cur_phys).map(|inter| (m, inter)))
        .max_by_key(|(_, inter)| inter.area());

    let reachable_mon = best_overlap.and_then(|(m, inter)| {
        let min_px = (RESCUE_MIN_VISIBLE_PT * m.scale).round() as i32;
        (inter.w >= min_px.min(cur_phys.w) && inter.h >= min_px.min(cur_phys.h)).then_some(m)
    });

    let center = PhysPoint { x: cur_phys.x + cur_phys.w / 2, y: cur_phys.y + cur_phys.h / 2 };
    let target = reachable_mon
        .or_else(|| best_overlap.map(|(m, _)| m))
        .or_else(|| layout.nearest(center))
        .or_else(|| layout.primary())?;

    let (fw, fh) = frame_logical_size(base_logical, zoom);
    let exp_w = ((fw * target.scale).round() as i32).max(1).min(target.work.w.max(1));
    let exp_h = ((fh * target.scale).round() as i32).max(1).min(target.work.h.max(1));
    let size_mismatch = (cur_phys.w - exp_w).abs() > 2 || (cur_phys.h - exp_h).abs() > 2;

    if reachable_mon.is_some() && !size_mismatch {
        return None;
    }

    let max_x = (target.work.right() - exp_w).max(target.work.x);
    let max_y = (target.work.bottom() - exp_h).max(target.work.y);
    let x = cur_phys.x.clamp(target.work.x, max_x);
    let y = cur_phys.y.clamp(target.work.y, max_y);
    let fixed = PhysRect::new(x, y, exp_w, exp_h);
    (fixed != cur_phys).then_some(fixed)
}

/// 테마·프레임 변경 시 핀의 현재 좌상단(`cur_pos`)과 배율(`zoom`)을 유지한 채 새 논리 크기를 work 안에 맞춘다.
pub fn clamp_pin_resize_at(cur_pos: PhysPoint, base_logical: (f64, f64), zoom: u32, layout: &MonitorLayout) -> Option<PhysRect> {
    if layout.monitors.is_empty() {
        return None;
    }
    let target = layout
        .monitor_at(cur_pos)
        .or_else(|| layout.nearest(cur_pos))
        .or_else(|| layout.primary())?;
    let (fw, fh) = frame_logical_size(base_logical, zoom);
    let w = ((fw * target.scale).round() as i32).max(1).min(target.work.w.max(1));
    let h = ((fh * target.scale).round() as i32).max(1).min(target.work.h.max(1));
    let max_x = (target.work.right() - w).max(target.work.x);
    let max_y = (target.work.bottom() - h).max(target.work.y);
    Some(PhysRect::new(cur_pos.x.clamp(target.work.x, max_x), cur_pos.y.clamp(target.work.y, max_y), w, h))
}

/// Ctrl+휠 한 칸: 위 = 진하게(+10), 아래 = 옅게(-10).
pub fn next_opacity(opacity: u32, dy: i32) -> u32 {
    let o = opacity.clamp(OPACITY_MIN, OPACITY_MAX) as i32;
    let step = if dy < 0 { 10 } else if dy > 0 { -10 } else { 0 };
    (o + step).clamp(OPACITY_MIN as i32, OPACITY_MAX as i32) as u32
}

/// UTF-8 문자 경계를 지키며 최대 `max_bytes` 이하로 자른다.
pub fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn format_rgba_label(r: u8, g: u8, b: u8, a: u8) -> String {
    if a == 255 {
        return format!("rgb({r}, {g}, {b})");
    }
    let alpha = (a as f64 / 255.0 * 100.0).round() / 100.0;
    let mut s = format!("{alpha:.2}");
    while s.contains('.') && (s.ends_with('0') || s.ends_with('.')) {
        let last = s.pop();
        if last == Some('.') {
            break;
        }
    }
    format!("rgba({r}, {g}, {b}, {s})")
}

fn format_hex_label(r: u8, g: u8, b: u8, a: u8) -> String {
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

/// 엄격한 색상 문자열 파서(`#RGB`, `#RRGGBB`, `#RGBA`, `#RRGGBBAA`, `rgb(...)`, `rgba(...)`).
pub fn parse_color(input: &str) -> Option<ParsedColor> {
    let t = input.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let (r, g, b, a) = match hex.len() {
            3 => {
                let bs = hex.as_bytes();
                let dup = |c: u8| -> Option<u8> {
                    let v = (c as char).to_digit(16)? as u8;
                    Some(v * 17)
                };
                (dup(bs[0])?, dup(bs[1])?, dup(bs[2])?, 255)
            }
            4 => {
                let bs = hex.as_bytes();
                let dup = |c: u8| -> Option<u8> {
                    let v = (c as char).to_digit(16)? as u8;
                    Some(v * 17)
                };
                (dup(bs[0])?, dup(bs[1])?, dup(bs[2])?, dup(bs[3])?)
            }
            6 => (
                u8::from_str_radix(&hex[0..2], 16).ok()?,
                u8::from_str_radix(&hex[2..4], 16).ok()?,
                u8::from_str_radix(&hex[4..6], 16).ok()?,
                255,
            ),
            8 => (
                u8::from_str_radix(&hex[0..2], 16).ok()?,
                u8::from_str_radix(&hex[2..4], 16).ok()?,
                u8::from_str_radix(&hex[4..6], 16).ok()?,
                u8::from_str_radix(&hex[6..8], 16).ok()?,
            ),
            _ => return None,
        };
        return Some(ParsedColor { r, g, b, a, hex: format_hex_label(r, g, b, a), rgb: format_rgba_label(r, g, b, a) });
    }

    let lower = t.to_ascii_lowercase();
    let (is_rgba, inner) = if let Some(s) = lower.strip_prefix("rgba(").and_then(|s| s.strip_suffix(')')) {
        (true, s)
    } else {
        let s = lower.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')'))?;
        (false, s)
    };

    let parts: Vec<&str> = if inner.contains(',') {
        inner.split(',').map(str::trim).collect()
    } else {
        inner.split_whitespace().collect()
    };
    let expected = if is_rgba { 4 } else { 3 };
    if parts.len() != expected || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let r = parts[0].parse::<u8>().ok()?;
    let g = parts[1].parse::<u8>().ok()?;
    let b = parts[2].parse::<u8>().ok()?;
    let a = if is_rgba {
        let raw_a = parts[3];
        if let Some(pct) = raw_a.strip_suffix('%') {
            let v = pct.trim().parse::<f64>().ok()?;
            if !v.is_finite() || !(0.0..=100.0).contains(&v) {
                return None;
            }
            (v / 100.0 * 255.0).round() as u8
        } else {
            let v = raw_a.parse::<f64>().ok()?;
            if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                return None;
            }
            (v * 255.0).round() as u8
        }
    } else {
        255
    };
    Some(ParsedColor { r, g, b, a, hex: format_hex_label(r, g, b, a), rgb: format_rgba_label(r, g, b, a) })
}

/// 텍스트 핀 편집 결과를 저장·표시용으로 정규화한 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizedPinText {
    pub full: String,
    pub display: String,
    pub truncated_lines: u32,
    pub truncated_chars: bool,
    pub trimmed_bytes: bool,
}

fn build_pin_text_display(full: &str) -> (String, u32, bool) {
    let total_lines = full.split('\n').count();
    let mut lines_out = Vec::new();
    let mut char_count = 0usize;
    let mut truncated_chars = false;
    let mut kept_lines = 0usize;

    for (idx, line) in full.split('\n').enumerate() {
        if idx >= MAX_PIN_TEXT_DISPLAY_LINES {
            break;
        }
        let line_chars = line.chars().count();
        let newline_cost = usize::from(idx > 0);
        if char_count + newline_cost + line_chars > MAX_PIN_TEXT_DISPLAY_CHARS {
            let avail = MAX_PIN_TEXT_DISPLAY_CHARS.saturating_sub(char_count + newline_cost);
            let partial: String = line.chars().take(avail).collect();
            if !partial.is_empty() || idx == 0 {
                lines_out.push(partial);
                kept_lines += 1;
            }
            truncated_chars = true;
            break;
        }
        lines_out.push(line.to_string());
        char_count += newline_cost + line_chars;
        kept_lines += 1;
    }

    let truncated_lines = total_lines.saturating_sub(kept_lines) as u32;
    (lines_out.join("\n"), truncated_lines, truncated_chars)
}

/// 텍스트 핀 편집 본문을 줄바꿈·64 KiB UTF-8 경계·화면 표시 한도(200줄/16,000자)에 맞춰 정규화한다.
/// 편집 중 색상 코드나 빈 문자열을 입력해도 텍스트 핀 성격을 그대로 유지한다.
pub fn normalize_pin_text_edit(raw: &str) -> NormalizedPinText {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let bounded = truncate_utf8_bytes(&normalized, MAX_CLIPBOARD_TEXT_BYTES);
    let trimmed_bytes = bounded.len() < normalized.len();
    let full = bounded.to_string();
    let (display, truncated_lines, truncated_chars) = build_pin_text_display(&full);
    NormalizedPinText {
        full,
        display,
        truncated_lines,
        truncated_chars,
        trimmed_bytes,
    }
}

/// 클립보드 문자열을 빈 문자열 · 색상 카드 · 평문 텍스트 카드로 분류한다.
pub fn classify_text(raw: &str) -> ClassifiedText {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let bounded = truncate_utf8_bytes(&normalized, MAX_CLIPBOARD_TEXT_BYTES);
    let trimmed = bounded.trim();
    if trimmed.is_empty() {
        return ClassifiedText::Empty;
    }
    if let Some(color) = parse_color(trimmed) {
        return ClassifiedText::Color(color);
    }

    let full = bounded.to_string();
    let (display, truncated_lines, truncated_chars) = build_pin_text_display(&full);
    ClassifiedText::Text {
        full,
        display,
        truncated_lines,
        truncated_chars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Monitor;

    #[test]
    fn 확대_단계는_끝에서_멈춘다() {
        assert_eq!(next_zoom(100, -1), 125);
        assert_eq!(next_zoom(100, 1), 90);
        assert_eq!(next_zoom(400, -1), 400);
        assert_eq!(next_zoom(10, 1), 10);
        assert_eq!(next_zoom(110, -1), 125, "단계 밖 값 → 위 단계");
        assert_eq!(next_zoom(110, 1), 100, "단계 밖 값 → 아래 단계");
        assert_eq!(next_zoom(100, 0), 100);
    }

    #[test]
    fn 끌기는_잡은_자리를_지키며_커서를_따라간다() {
        let a = PinDragAnchor { origin: (100.0, 200.0), size: (400.0, 300.0), cursor: (150.0, 230.0) };
        // 같은 크기: 커서 이동량만큼 그대로
        assert_eq!(a.origin_at((150.0, 230.0), (400.0, 300.0)), Some((100.0, 200.0)));
        assert_eq!(a.origin_at((-250.0, 1030.0), (400.0, 300.0)), Some((-300.0, 1000.0)));
        // 배율이 두 배인 화면으로 넘어가 물리 크기가 두 배가 되어도 커서는 창 안 같은 비율 자리(왼쪽에서 50/400)
        assert_eq!(a.origin_at((2000.0, 500.0), (800.0, 600.0)), Some((1900.0, 440.0)));
        // 비정상 값은 옮기지 않는다
        assert_eq!(a.origin_at((f64::NAN, 0.0), (400.0, 300.0)), None);
        assert_eq!(a.origin_at((0.0, 0.0), (f64::INFINITY, 300.0)), None);
        // 크기 0(측정 실패)은 처음 잡은 거리 그대로
        let z = PinDragAnchor { origin: (0.0, 0.0), size: (0.0, 0.0), cursor: (10.0, 10.0) };
        assert_eq!(z.origin_at((30.0, 40.0), (0.0, 0.0)), Some((20.0, 30.0)));
    }

    #[test]
    fn 표시_축소본은_원본_비율을_지키고_필요할_때만_만든다() {
        // 1528×13232 원본을 10%(153×1323 칸)로 그리면 같은 비율의 축소본(두 축 모두 칸 이상)
        assert_eq!(display_downsample_size((1528, 13232), (153, 1323)), Some((153, 1325)));
        // studio 막대(31px)·틀(6px)로 칸 비율이 원본과 달라도 두 축 모두 덮는 균일 배율 → 찌그러짐 없음
        let (w, h) = display_downsample_size((2000, 1000), (412, 237)).unwrap();
        assert_eq!((w, h), (474, 237));
        assert!((w as f64 / h as f64 - 2.0).abs() < 0.01);
        // 65% 이상으로 그리면 원본 그대로
        assert_eq!(display_downsample_size((1000, 1000), (650, 650)), None);
        assert_eq!(display_downsample_size((1000, 1000), (1200, 1200)), None);
        assert_eq!(display_downsample_size((1000, 1000), (649, 649)), Some((649, 649)));
        // 크기 0은 만들지 않는다
        assert_eq!(display_downsample_size((0, 10), (5, 5)), None);
        assert_eq!(display_downsample_size((10, 10), (0, 5)), None);
        // 극단적으로 가는 그림: 짧은 축 1px을 덮는 균일 배율(최소 1px, 원본 비율 유지)
        assert_eq!(display_downsample_size((16_000, 4), (100, 1)), Some((4000, 1)));
    }

    #[test]
    fn 커서_자리를_그대로_두고_커진다() {
        let cur = PhysRect::new(100, 100, 400, 200);
        // 커서가 창 왼쪽 위 → 왼쪽 위 고정
        assert_eq!(zoom_rect(cur, 400, 200, 200, (0.0, 0.0)), PhysRect::new(100, 100, 800, 400));
        // 가운데 → 가운데 고정
        assert_eq!(zoom_rect(cur, 400, 200, 200, (0.5, 0.5)), PhysRect::new(-100, 0, 800, 400));
        // 50%로 줄이면 오른쪽 아래 기준
        assert_eq!(zoom_rect(cur, 400, 200, 50, (1.0, 1.0)), PhysRect::new(300, 200, 200, 100));
        // 아주 작은 그림도 1 px 아래로 안 감
        assert_eq!(zoom_rect(PhysRect::new(0, 0, 3, 3), 3, 3, 10, (0.0, 0.0)).w, 1);
    }

    #[test]
    fn 투명도는_20에서_100() {
        assert_eq!(next_opacity(100, 1), 90);
        assert_eq!(next_opacity(20, 1), 20);
        assert_eq!(next_opacity(90, -1), 100);
        assert_eq!(next_opacity(100, -1), 100);
        assert_eq!(next_opacity(5, 0), 20, "범위 밖 값은 안으로");
    }

    #[test]
    fn 색상_5종_파싱과_오입력_거절() {
        let a = parse_color("  #f90  ").unwrap();
        assert_eq!((a.r, a.g, a.b, a.a, a.hex.as_str(), a.rgb.as_str()), (255, 153, 0, 255, "#FF9900", "rgb(255, 153, 0)"));

        let b = parse_color("#ff9f0a80").unwrap();
        assert_eq!((b.r, b.g, b.b, b.a, b.hex.as_str()), (255, 159, 10, 128, "#FF9F0A80"));
        assert_eq!(b.rgb, "rgba(255, 159, 10, 0.5)");

        let c = parse_color("RGB(10, 20, 30)").unwrap();
        assert_eq!(c.hex, "#0A141E");

        let d = parse_color("rgba(10, 20, 30, 50%)").unwrap();
        assert_eq!((d.a, d.hex.as_str()), (128, "#0A141E80"));

        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("rgb(256, 0, 0)"), None);
        assert_eq!(parse_color("rgba(0, 0, 0, 1.5)"), None);
        assert_eq!(parse_color("hello #fff"), None);
    }

    #[test]
    fn 텍스트_분류는_공백_색상_줄수상한을_구분한다() {
        assert_eq!(classify_text("   \n\t "), ClassifiedText::Empty);
        assert!(matches!(classify_text(" #2f6fed "), ClassifiedText::Color(_)));

        let long_lines: String = (1..=225).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\r\n");
        let ClassifiedText::Text { full, display, truncated_lines, truncated_chars } = classify_text(&long_lines) else {
            panic!("expected text");
        };
        assert_eq!(full.split('\n').count(), 225);
        assert_eq!(display.split('\n').count(), MAX_PIN_TEXT_DISPLAY_LINES);
        assert_eq!(truncated_lines, 25);
        assert!(!truncated_chars);

        let long_single = "가".repeat(MAX_PIN_TEXT_DISPLAY_CHARS + 500);
        let ClassifiedText::Text { display, truncated_chars, .. } = classify_text(&long_single) else {
            panic!("expected text");
        };
        assert_eq!(display.chars().count(), MAX_PIN_TEXT_DISPLAY_CHARS);
        assert!(truncated_chars);
    }

    #[test]
    fn 초거대_초소형_이미지_정규화와_단조_확대() {
        // 16384x16384 @ 1x on 1920x1040 work: 10%에서도 80%(1536x832)를 넘으므로 base_logical 정규화
        let (base, init_zoom) = normalize_clipboard_image_base(16_384, 16_384, 1.0, (1920.0, 1040.0));
        assert_eq!(init_zoom, 10);
        let init_frame = frame_logical_size(base, init_zoom);
        assert!(init_frame.0 <= 1920.0 * 0.80 + 0.1 && init_frame.1 <= 1040.0 * 0.80 + 0.1);
        assert!(frame_logical_size(base, next_zoom(init_zoom, -1)).0 > init_frame.0, "휠 위 = 커져야 함");

        // 1x1 초소형 @ 2x = base_logical 0.5x0.5 → 프레임은 36x36 pt 유지, zoom 100%
        let (tiny_base, tiny_zoom) = normalize_clipboard_image_base(1, 1, 2.0, (1440.0, 860.0));
        assert_eq!(tiny_zoom, 100);
        assert_eq!(frame_logical_size(tiny_base, tiny_zoom), (MIN_PIN_FRAME_PT, MIN_PIN_FRAME_PT));
        let grown = frame_logical_size(tiny_base, next_zoom(tiny_zoom, -1));
        assert_eq!(grown, (MIN_PIN_FRAME_PT, MIN_PIN_FRAME_PT), "여백 틀 안에서는 36pt 유지");
    }

    #[test]
    fn 음수_좌표_모니터_캐스케이드와_구조() {
        let work = LogicalRect { x: -1920.0, y: -200.0, w: 1920.0, h: 1040.0 };
        let cursor = LogicalPoint { x: -1900.0, y: -190.0 };
        let existing = vec![LogicalPoint { x: -1920.0, y: -200.0 }];
        let placed = place_pin_logical(cursor, (200.0, 100.0), work, &existing);
        assert_eq!(placed.x, -1920.0 + CASCADE_STEP_PT);
        assert_eq!(placed.y, -200.0 + CASCADE_STEP_PT);

        let layout = MonitorLayout::new(vec![
            Monitor { id: 0, bounds: PhysRect::new(0, 0, 1920, 1080), work: PhysRect::new(0, 0, 1920, 1040), scale: 1.0, primary: true },
        ]);
        // 연결 해제된 옛 보조 모니터 좌표(2200, 100)는 주 모니터 work 안으로 구조된다
        assert_eq!(
            rescue_rect_to_layout(PhysRect::new(2200, 100, 300, 200), &layout),
            Some(PhysRect::new(1620, 100, 300, 200))
        );
        // 충분히 안쪽에 있는 핀은 그대로 둔다
        assert_eq!(rescue_rect_to_layout(PhysRect::new(100, 100, 300, 200), &layout), None);
    }

    #[test]
    fn 멀티_dpi_핀_구조는_배율에_맞춰_물리_크기를_재계산한다() {
        // 2x Retina 모니터가 분리되어 1x FHD 모니터로 떨어졌을 때: 200x100pt @ 2x = 400x200px → 1x에서는 200x100px로 보정
        let fhd = MonitorLayout::new(vec![
            Monitor { id: 0, bounds: PhysRect::new(0, 0, 1920, 1080), work: PhysRect::new(0, 0, 1920, 1040), scale: 1.0, primary: true },
        ]);
        assert_eq!(
            rescue_pin_to_layout(PhysRect::new(2200, 100, 400, 200), (200.0, 100.0), 100, &fhd),
            Some(PhysRect::new(1720, 100, 200, 100))
        );
        // 이미 1x 위에서 200x100px로 올바르게 떠 있으면 건드리지 않는다
        assert_eq!(rescue_pin_to_layout(PhysRect::new(100, 100, 200, 100), (200.0, 100.0), 100, &fhd), None);
        // 리사이즈 제자리 보정은 x, y를 work 안에서만 유지한다
        assert_eq!(
            clamp_pin_resize_at(PhysPoint { x: 1850, y: 980 }, (240.0, 120.0), 100, &fhd),
            Some(PhysRect::new(1680, 920, 240, 120))
        );
    }

    #[test]
    fn 테마_선택기는_7종만_허용하고_랜덤_연속_중복을_피한다() {
        assert_eq!(PIN_THEMES.len(), 7);
        assert!(!is_valid_pin_theme("graphite-paper"));
        assert!(!is_valid_pin_theme("ink-editorial"));
        assert!(!is_valid_pin_theme("mono-terminal"));

        let mut prefs = PinStylePrefs {
            mode: "mix-sequential".into(),
            mix_pool: vec!["frosted-tahoe".into(), "butter-note".into(), "lavender-mist".into()],
            ..Default::default()
        };
        let mut picker = PinThemePicker::default();
        let seq = [
            picker.pick(&prefs, PinContentKind::Text),
            picker.pick(&prefs, PinContentKind::Text),
            picker.pick(&prefs, PinContentKind::Text),
            picker.pick(&prefs, PinContentKind::Text),
        ];
        assert_eq!(seq, ["frosted-tahoe", "butter-note", "lavender-mist", "frosted-tahoe"]);

        prefs.mode = "mix-random".into();
        prefs.mix_pool = vec!["obsidian-glass".into(), "sage-botanical".into()];
        let mut prev = picker.pick(&prefs, PinContentKind::Image);
        for _ in 0..12 {
            let next = picker.pick(&prefs, PinContentKind::Image);
            assert_ne!(next, prev, "2개 이상 풀에서는 직전과 같은 테마를 연속 배정하지 않음");
            prev = next;
        }

        prefs.mode = "by-kind".into();
        assert_eq!(picker.pick(&prefs, PinContentKind::Text), "butter-note");
        assert_eq!(picker.pick(&prefs, PinContentKind::Image), "studio-window");
        assert_eq!(picker.pick(&prefs, PinContentKind::Color), "frosted-tahoe");
    }

    #[test]
    fn 이미지_8방향_리사이즈_비율고정_shift_자유비율_및_100퍼센트_스냅() {
        let work = LogicalRect { x: 0.0, y: 0.0, w: 1920.0, h: 1040.0 };
        let input = ResizeSessionInput {
            kind: PinContentKind::Image,
            dir: ResizeDir::SE,
            start_rect: LogicalRect { x: 100.0, y: 100.0, w: 400.0, h: 200.0 },
            natural_size: (400.0, 200.0),
            work_rect: work,
            insets: PinChromeInsets::default(),
            min_size: IMAGE_USER_MIN_LOGICAL,
            max_size: (1728.0, 936.0),
        };
        // 기본 비율 고정(SE +200x, +20y → 2:1 유지해 600x300, 좌상단 100,100 고정)
        let locked = compute_pin_resize(&input, 200.0, 20.0, false);
        assert_eq!(locked.rect, LogicalRect { x: 100.0, y: 100.0, w: 600.0, h: 300.0 });
        assert!(!locked.aspect_free);
        assert!(!locked.snapped_100);
        assert_eq!(locked.scale_pct, 150);

        // Shift 자유 비율(가로+세로 독립, SE 기준 우측 +200, 하단 +20 → 600x220)
        let free = compute_pin_resize(&input, 200.0, 20.0, true);
        assert_eq!(free.rect, LogicalRect { x: 100.0, y: 100.0, w: 600.0, h: 220.0 });
        assert!(free.aspect_free);

        // 100% 자석 스냅(397x198 부근으로 드래그 → 정확히 400x200, snapped_100=true)
        let snap = compute_pin_resize(&input, -3.0, -1.0, false);
        assert_eq!(snap.rect, LogicalRect { x: 100.0, y: 100.0, w: 400.0, h: 200.0 });
        assert!(snap.snapped_100);
        assert_eq!(snap.scale_pct, 100);

        // 변(E) 드래그 + 비율 고정: 우측 변 확장, 좌측 변 고정, 세로는 중심 대칭 확장
        let edge_e = ResizeSessionInput { dir: ResizeDir::E, ..input };
        let res_e = compute_pin_resize(&edge_e, 100.0, 0.0, false);
        assert_eq!(res_e.rect, LogicalRect { x: 100.0, y: 75.0, w: 500.0, h: 250.0 });

        // 북서(NW) 코너 드래그: 우하단(500, 300) 고정
        let corner_nw = ResizeSessionInput { dir: ResizeDir::NW, ..input };
        let res_nw = compute_pin_resize(&corner_nw, -100.0, -20.0, false);
        assert_eq!(res_nw.rect, LogicalRect { x: 0.0, y: 50.0, w: 500.0, h: 250.0 });

        // Studio 프레임 인셋(6, 6, 31, 6)이 있을 때는 내부 이미지 비율 보존
        let framed = ResizeSessionInput {
            dir: ResizeDir::SE,
            start_rect: LogicalRect { x: 50.0, y: 50.0, w: 212.0, h: 137.0 }, // 내부 200x100 + 인셋 (12, 37)
            natural_size: (212.0, 137.0),
            insets: PinChromeInsets { left: 6.0, right: 6.0, top: 31.0, bottom: 6.0 },
            ..input
        };
        let res_framed = compute_pin_resize(&framed, 200.0, 10.0, false);
        assert_eq!(res_framed.content_size, (400.0, 200.0));
        assert_eq!(res_framed.rect.w, 412.0);
        assert_eq!(res_framed.rect.h, 237.0);
    }

    #[test]
    fn 텍스트_변_상자_리사이즈와_코너_비례_스케일_분기() {
        let work = LogicalRect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 };
        let base = ResizeSessionInput {
            kind: PinContentKind::Text,
            dir: ResizeDir::E,
            start_rect: LogicalRect { x: 100.0, y: 100.0, w: 300.0, h: 150.0 },
            natural_size: (300.0, 150.0),
            work_rect: work,
            insets: PinChromeInsets::default(),
            min_size: TEXT_USER_MIN_LOGICAL,
            max_size: (work.w * 0.90, work.h * 0.90),
        };
        // 변(E): 항상 상자만 늘어나고 세로는 그대로
        let edge_res = compute_pin_resize(&base, 120.0, 30.0, false);
        assert_eq!(edge_res.rect, LogicalRect { x: 100.0, y: 100.0, w: 420.0, h: 150.0 });
        assert!(!edge_res.aspect_free);

        // 코너(SE) 기본: 비율 고정(450x225)
        let corner = ResizeSessionInput { dir: ResizeDir::SE, ..base };
        let corner_locked = compute_pin_resize(&corner, 150.0, 10.0, false);
        assert_eq!(corner_locked.rect, LogicalRect { x: 100.0, y: 100.0, w: 450.0, h: 225.0 });
        assert!(!corner_locked.aspect_free);

        // 코너(SE) + Shift: 자유 비율 상자 리사이즈(450x180)
        let corner_free = compute_pin_resize(&corner, 150.0, 30.0, true);
        assert_eq!(corner_free.rect, LogicalRect { x: 100.0, y: 100.0, w: 450.0, h: 180.0 });
        assert!(corner_free.aspect_free);
    }

    #[test]
    fn 외부_서식_툴바_4단계_캐스케이드_및_가림률_0() {
        let work = LogicalRect { x: 0.0, y: 0.0, w: 1280.0, h: 800.0 };
        let overlap = |a: LogicalRect, b: LogicalRect| -> f64 {
            let x = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
            let y = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
            x.max(0.0) * y.max(0.0)
        };

        // 1순위: 화면 중앙 카드 → Below + Down
        let center_card = LogicalRect { x: 400.0, y: 200.0, w: 320.0, h: 180.0 };
        let below = place_pin_toolbar(&ToolbarPlacementInput {
            card_rect: center_card,
            anchor_rect: None,
            work_rect: work,
            bar_size: (440.0, 38.0),
            sub_size: Some((220.0, 180.0)),
            gap: 10.0,
            pad: 24.0,
            sub_gap: 6.0,
            preferred_side: None,
            manual_offset: None,
        });
        assert_eq!(below.side, ToolbarSide::Below);
        assert_eq!(below.sub_dir, SubPopoverDir::Down);
        let bar_world = LogicalRect {
            x: below.window_rect.x + below.bar_offset.0,
            y: below.window_rect.y + below.bar_offset.1,
            w: 440.0,
            h: 38.0,
        };
        assert_eq!(overlap(center_card, bar_world), 0.0);

        // 2순위: 화면 하단에 가까운 카드 + 서브 팝오버 열림 → Above + Up
        let low_card = LogicalRect { x: 400.0, y: 520.0, w: 320.0, h: 200.0 };
        let above = place_pin_toolbar(&ToolbarPlacementInput {
            card_rect: low_card,
            anchor_rect: None,
            work_rect: work,
            bar_size: (440.0, 38.0),
            sub_size: Some((220.0, 160.0)),
            gap: 10.0,
            pad: 24.0,
            sub_gap: 6.0,
            preferred_side: Some(ToolbarSide::Below),
            manual_offset: None,
        });
        assert_eq!(above.side, ToolbarSide::Above);
        assert_eq!(above.sub_dir, SubPopoverDir::Up);
        let bar_world_above = LogicalRect {
            x: above.window_rect.x + above.bar_offset.0,
            y: above.window_rect.y + above.bar_offset.1,
            w: 440.0,
            h: 38.0,
        };
        assert_eq!(overlap(low_card, bar_world_above), 0.0);
        let sub_off = above.sub_offset.unwrap();
        let sub_world = LogicalRect {
            x: above.window_rect.x + sub_off.0,
            y: above.window_rect.y + sub_off.1,
            w: 220.0,
            h: 160.0,
        };
        assert_eq!(overlap(low_card, sub_world), 0.0, "서브 팝오버도 카드 위로 올라가 가림 없음");

        // 3순위: 세로로 꽉 찬 카드(좌쪽 배치) → Right
        let tall_left = LogicalRect { x: 40.0, y: 12.0, w: 340.0, h: 770.0 };
        let right = place_pin_toolbar(&ToolbarPlacementInput {
            card_rect: tall_left,
            anchor_rect: None,
            work_rect: work,
            bar_size: (440.0, 38.0),
            sub_size: None,
            gap: 10.0,
            pad: 24.0,
            sub_gap: 6.0,
            preferred_side: None,
            manual_offset: None,
        });
        assert_eq!(right.side, ToolbarSide::Right);

        // 4순위: 세로로 꽉 찬 카드(우측 배치) → Left
        let tall_right = LogicalRect { x: 880.0, y: 12.0, w: 360.0, h: 770.0 };
        let left = place_pin_toolbar(&ToolbarPlacementInput {
            card_rect: tall_right,
            anchor_rect: None,
            work_rect: work,
            bar_size: (440.0, 38.0),
            sub_size: None,
            gap: 10.0,
            pad: 24.0,
            sub_gap: 6.0,
            preferred_side: None,
            manual_offset: None,
        });
        assert_eq!(left.side, ToolbarSide::Left);
    }

    #[test]
    fn 텍스트_핀_편집_정규화는_줄바꿈_바이트상한_표시상한을_지키고_색상코드와_빈문자열을_텍스트로_유지한다() {
        // 1. CRLF/CR 정규화 및 색상 코드 텍스트 유지
        let color_like = normalize_pin_text_edit("#FF5733\r\n둘째 줄\r셋째 줄");
        assert_eq!(color_like.full, "#FF5733\n둘째 줄\n셋째 줄");
        assert_eq!(color_like.display, "#FF5733\n둘째 줄\n셋째 줄");
        assert_eq!(color_like.truncated_lines, 0);
        assert!(!color_like.truncated_chars);
        assert!(!color_like.trimmed_bytes);

        let pure_hex = normalize_pin_text_edit("#0A84FF");
        assert_eq!(pure_hex.full, "#0A84FF");
        assert_eq!(pure_hex.display, "#0A84FF");

        // 2. 빈 문자열 허용
        let empty = normalize_pin_text_edit("");
        assert_eq!(empty.full, "");
        assert_eq!(empty.display, "");
        assert_eq!(empty.truncated_lines, 0);

        // 3. 200줄 초과 표시 절단
        let many_lines = (1..=205).map(|i| format!("line-{i}")).collect::<Vec<_>>().join("\n");
        let res_lines = normalize_pin_text_edit(&many_lines);
        assert_eq!(res_lines.full, many_lines);
        assert_eq!(res_lines.display.split('\n').count(), MAX_PIN_TEXT_DISPLAY_LINES);
        assert_eq!(res_lines.truncated_lines, 5);
        assert!(!res_lines.truncated_chars);
        assert!(!res_lines.trimmed_bytes);

        // 4. 16,000자 초과 표시 절단
        let long_line = "a".repeat(MAX_PIN_TEXT_DISPLAY_CHARS + 50);
        let res_chars = normalize_pin_text_edit(&long_line);
        assert_eq!(res_chars.full.len(), MAX_PIN_TEXT_DISPLAY_CHARS + 50);
        assert_eq!(res_chars.display.chars().count(), MAX_PIN_TEXT_DISPLAY_CHARS);
        assert!(res_chars.truncated_chars);
        assert!(!res_chars.trimmed_bytes);

        // 5. 64 KiB UTF-8 경계(한글 3바이트) 절단
        let korean_over = "가".repeat((MAX_CLIPBOARD_TEXT_BYTES / 3) + 10);
        let res_bytes = normalize_pin_text_edit(&korean_over);
        assert!(res_bytes.full.len() <= MAX_CLIPBOARD_TEXT_BYTES);
        assert_eq!(res_bytes.full.len() % 3, 0);
        assert!(res_bytes.trimmed_bytes);
    }
}
