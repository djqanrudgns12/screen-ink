//! 정지 이미지 다루기: 모니터를 넘는 범위 자르기 · 섬 썸네일 · 단색 판정(02 §1.6 추천 칩).
//! 입력·출력 모두 BGRA(위→아래). 결과의 알파는 255(R-OUT-3: 투명 픽셀이 없으면 알파를 빼서 저장).

use crate::geometry::{PhysPoint, PhysRect};

/// 모니터 한 장(가상 화면 물리 px 경계 + 픽셀).
#[derive(Clone, Copy)]
pub struct FrameRef<'a> {
    pub bounds: PhysRect,
    pub w: u32,
    pub h: u32,
    pub bgra: &'a [u8],
}

/// 범위 `r`을 잘라 한 장으로. 모니터 사이 틈은 검정(불투명).
pub fn crop(frames: &[FrameRef], r: PhysRect) -> (u32, u32, Vec<u8>) {
    let (w, h) = (r.w.max(0) as usize, r.h.max(0) as usize);
    let Some(total_bytes) = w.checked_mul(h).and_then(|px| px.checked_mul(4)) else {
        return (0, 0, Vec::new());
    };
    let mut out = vec![0u8; total_bytes];
    for px in out.chunks_exact_mut(4) {
        px[3] = 255;
    }
    for f in frames {
        let Some(part) = f.bounds.intersect(&r) else { continue };
        let Some(row_len) = (part.w.max(0) as usize).checked_mul(4) else { continue };
        for y in 0..part.h {
            let sy = (part.y - f.bounds.y + y) as usize;
            let sx = (part.x - f.bounds.x) as usize;
            let Some(src) = sy.checked_mul(f.w as usize).and_then(|v| v.checked_add(sx)).and_then(|v| v.checked_mul(4)) else {
                continue;
            };
            let dy = (part.y - r.y + y) as usize;
            let dx = (part.x - r.x) as usize;
            let Some(dst) = dy.checked_mul(w).and_then(|v| v.checked_add(dx)).and_then(|v| v.checked_mul(4)) else {
                continue;
            };
            if let (Some(s), Some(d)) = (
                src.checked_add(row_len).and_then(|end| f.bgra.get(src..end)),
                dst.checked_add(row_len).and_then(|end| out.get_mut(dst..end)),
            ) {
                d.copy_from_slice(s);
                for px in d.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }
        }
    }
    (w as u32, h as u32, out)
}

/// 자유형 경로를 홀짝 채우기 규칙으로 닫아 바깥 픽셀을 투명하게 만든다.
pub fn mask_polygon(pixels: &mut [u8], rect: PhysRect, points: &[PhysPoint]) {
    let mut crossings = Vec::with_capacity(points.len());
    for (row, output) in pixels.chunks_exact_mut(rect.w as usize * 4).enumerate() {
        let y = rect.y as f64 + row as f64 + 0.5;
        crossings.clear();
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            if (a.y as f64 > y) != (b.y as f64 > y) {
                let x = a.x as f64 + (y - a.y as f64) * (b.x - a.x) as f64 / (b.y - a.y) as f64;
                crossings.push(x - rect.x as f64);
            }
        }
        crossings.sort_unstable_by(f64::total_cmp);
        let mut kept = 0;
        for pair in crossings.chunks_exact(2) {
            let left = (pair[0] - 0.5).ceil().clamp(0., rect.w as f64) as usize * 4;
            let right = (pair[1] - 0.5).ceil().clamp(0., rect.w as f64) as usize * 4;
            output[kept..left].fill(0);
            kept = right;
        }
        output[kept..].fill(0);
    }
}

/// 연속 프레임 세로 맞춤 결과: 이동량(물리 px)과 위·아래 고정 띠 높이.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollMatch {
    pub offset: u32,
    pub top_trim: u32,
    pub bottom_trim: u32,
}

/// 연속 BGRA 프레임의 세로 이동량. 겹침이 충분하고 다른 후보보다 뚜렷할 때만 연결한다.
pub fn vertical_scroll_offset(w: u32, h: u32, previous: &[u8], next: &[u8]) -> Option<u32> {
    vertical_scroll_match(w, h, previous, next).map(|m| m.offset)
}

/// 연속 BGRA 프레임에서 고정 상·하단 띠(최대 높이 30%)를 뺀 세로 이동량과 트리밍 정보를 찾는다.
pub fn vertical_scroll_match(w: u32, h: u32, previous: &[u8], next: &[u8]) -> Option<ScrollMatch> {
    let (w, h) = (w as usize, h as usize);
    let expected = w.checked_mul(h).and_then(|px| px.checked_mul(4))?;
    if w < 8 || h < 32 || previous.len() != expected || previous.len() != next.len() {
        return None;
    }
    if previous == next {
        return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
    }

    const COLS: usize = 24;
    let span_w = (w - w / 8).max(1);
    let mut xs = [0usize; COLS];
    for (col, slot) in xs.iter_mut().enumerate() {
        *slot = ((2 * col + 1) * span_w / (COLS * 2)).min(w - 1);
    }

    let sample_rgb = |pixels: &[u8], x: usize, y: usize| -> [u8; 3] {
        let i = (y * w + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };

    // 바닥 도달 선검사: 커서 깜빡임·시계 같은 1~2% 국소 변화가 있어도 변화가 거의 없으면 정지로 본다.
    {
        let mut informative = 0usize;
        let mut identical = 0usize;
        let mut total_matches = 0usize;
        for row in 0..40 {
            let y = (2 * row + 1) * h / 80;
            let upper = y.saturating_sub(2);
            let mut matches = 0usize;
            let mut texture = false;
            for &x in &xs {
                let base = sample_rgb(previous, x, y);
                let curr = sample_rgb(next, x, y);
                if base.iter().zip(curr).all(|(a, b)| a.abs_diff(b) <= 5) {
                    matches += 1;
                }
                texture |= base != sample_rgb(previous, x, upper) || curr != sample_rgb(next, x, upper);
            }
            total_matches += matches;
            if texture {
                informative += 1;
                identical += matches;
            }
        }
        let all_match = total_matches * 1000 / (40 * COLS);
        let stationary = if informative >= 4 { identical * 1000 / (informative * COLS) } else { all_match };
        if (informative >= 4 && stationary >= 970 && all_match >= 970) || (informative < 4 && all_match >= 970) {
            return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
        }
    }

    // 위·아래 고정 헤더/푸터 띠(최대 영역 높이의 30%) 트리밍
    let row_same = |y: usize| -> bool {
        let mut same = 0usize;
        for &x in &xs {
            let a = sample_rgb(previous, x, y);
            let b = sample_rgb(next, x, y);
            if a.iter().zip(b).all(|(ca, cb)| ca.abs_diff(cb) <= 5) {
                same += 1;
            }
        }
        same >= COLS - 1
    };
    let max_trim = h * 30 / 100;
    let mut top_trim = (0..max_trim).take_while(|&y| row_same(y)).count();
    let mut bottom_trim = (0..max_trim).take_while(|&k| row_same(h - 1 - k)).count();
    let mut mid_h = h.saturating_sub(top_trim + bottom_trim);
    if mid_h < 32 {
        top_trim = 0;
        bottom_trim = 0;
        mid_h = h;
    }

    let min_overlap = (mid_h / 4).max(28);
    if mid_h <= min_overlap {
        return None;
    }
    let max_offset = mid_h - min_overlap;

    // 캐시 친화 24열 스트립([top_trim .. h - bottom_trim]) 추출
    let mut prev_strip = Vec::with_capacity(mid_h * COLS * 3);
    let mut next_strip = Vec::with_capacity(mid_h * COLS * 3);
    for y in top_trim..h - bottom_trim {
        for &x in &xs {
            prev_strip.extend_from_slice(&sample_rgb(previous, x, y));
            next_strip.extend_from_slice(&sample_rgb(next, x, y));
        }
    }

    let strip_px = |strip: &[u8], y: usize, col: usize| -> [u8; 3] {
        let i = (y * COLS + col) * 3;
        [strip[i], strip[i + 1], strip[i + 2]]
    };

    let score = |offset: usize| -> usize {
        let overlap = mid_h - offset;
        let mut informative = 0usize;
        let mut identical = 0usize;
        for row in 0..40 {
            let y = (2 * row + 1) * overlap / 80;
            let upper = y.saturating_sub(2);
            let mut matches = 0usize;
            let mut texture = false;
            for col in 0..COLS {
                let base = strip_px(&prev_strip, y + offset, col);
                let curr = strip_px(&next_strip, y, col);
                if base.iter().zip(curr).all(|(a, b)| a.abs_diff(b) <= 5) {
                    matches += 1;
                }
                texture |= base != strip_px(&prev_strip, upper + offset, col) || curr != strip_px(&next_strip, upper, col);
            }
            if texture {
                informative += 1;
                identical += matches;
            }
        }
        if informative < 4 {
            return 0;
        }
        identical * 1000 / (informative * COLS)
    };

    // 2단계 탐색: (1) 8개 대표 열 × 6행 박스 합 서명으로 4px 간격 거친 탐색 → (2) 상위 시드 ±6 정밀 평가
    const COARSE_COLS: [usize; 8] = [1, 4, 7, 10, 13, 16, 19, 22];
    const BOX_CH: usize = 8 * 3;
    const BOX_H: usize = 6;
    let box_rows = mid_h - BOX_H + 1;
    let build_boxes = |strip: &[u8]| -> Vec<u16> {
        let mut boxes = vec![0u16; box_rows * BOX_CH];
        let mut acc = [0u16; BOX_CH];
        for y in 0..BOX_H {
            for (ci, &col) in COARSE_COLS.iter().enumerate() {
                let p = strip_px(strip, y, col);
                acc[ci * 3] += u16::from(p[0]);
                acc[ci * 3 + 1] += u16::from(p[1]);
                acc[ci * 3 + 2] += u16::from(p[2]);
            }
        }
        boxes[..BOX_CH].copy_from_slice(&acc);
        for y in 1..box_rows {
            for (ci, &col) in COARSE_COLS.iter().enumerate() {
                let add = strip_px(strip, y + BOX_H - 1, col);
                let sub = strip_px(strip, y - 1, col);
                for ch in 0..3 {
                    acc[ci * 3 + ch] = acc[ci * 3 + ch] + u16::from(add[ch]) - u16::from(sub[ch]);
                }
            }
            boxes[y * BOX_CH..(y + 1) * BOX_CH].copy_from_slice(&acc);
        }
        boxes
    };
    let prev_box = build_boxes(&prev_strip);
    let next_box = build_boxes(&next_strip);

    let coarse_err = |offset: usize| -> u32 {
        let overlap = mid_h - offset;
        let box_overlap = overlap.saturating_sub(BOX_H - 1);
        if box_overlap == 0 {
            return u32::MAX;
        }
        let samples = box_overlap.min(32);
        let mut informative_rows = 0u32;
        let mut sum_l1 = 0u32;
        for s in 0..samples {
            let y = (2 * s + 1) * box_overlap / (2 * samples);
            let upper = y.saturating_sub(BOX_H);
            let prev_row = &prev_box[(y + offset) * BOX_CH..(y + offset + 1) * BOX_CH];
            let next_row = &next_box[y * BOX_CH..(y + 1) * BOX_CH];
            let prev_up = &prev_box[(upper + offset) * BOX_CH..(upper + offset + 1) * BOX_CH];
            let next_up = &next_box[upper * BOX_CH..(upper + 1) * BOX_CH];
            let prev_tex: u32 = prev_row.iter().zip(prev_up).map(|(&a, &b)| u32::from(a.abs_diff(b))).sum();
            let next_tex: u32 = next_row.iter().zip(next_up).map(|(&a, &b)| u32::from(a.abs_diff(b))).sum();
            if prev_tex > 24 || next_tex > 24 {
                informative_rows += 1;
                sum_l1 += prev_row.iter().zip(next_row).map(|(&a, &b)| u32::from(a.abs_diff(b))).sum::<u32>();
            }
        }
        if informative_rows < 3 {
            u32::MAX
        } else {
            sum_l1 / informative_rows
        }
    };

    let mut coarse: Vec<(usize, u32)> = (0..=max_offset).step_by(4).map(|o| (o, coarse_err(o))).collect();
    if max_offset % 4 != 0 {
        coarse.push((max_offset, coarse_err(max_offset)));
    }
    coarse.sort_unstable_by_key(|&(o, e)| (e, o));

    let radius = (mid_h / 64).max(4);
    let seed_sep = radius.saturating_sub(6).max(6);
    let mut seeds: Vec<usize> = Vec::with_capacity(6);
    for (o, err) in coarse {
        if err == u32::MAX {
            break;
        }
        if seeds.iter().all(|&s| s.abs_diff(o) >= seed_sep) {
            seeds.push(o);
            if seeds.len() == 6 {
                break;
            }
        }
    }

    let mut scores = vec![None; max_offset + 1];
    scores[0] = Some(score(0));
    for c in seeds {
        let lo = c.saturating_sub(6);
        let hi = (c + 6).min(max_offset);
        for (o, slot) in scores.iter_mut().enumerate().take(hi + 1).skip(lo) {
            if slot.is_none() {
                *slot = Some(score(o));
            }
        }
    }

    let (best_offset, best) = scores
        .iter()
        .enumerate()
        .filter_map(|(o, s)| s.map(|v| (o, v)))
        .fold((0usize, scores[0].unwrap_or(0)), |acc, (o, v)| if v > acc.1 { (o, v) } else { acc });
    let runner_up = scores
        .iter()
        .enumerate()
        .filter_map(|(o, s)| s.map(|v| (o, v)))
        .filter(|&(o, _)| o.abs_diff(best_offset) > radius)
        .map(|(_, v)| v)
        .max()
        .unwrap_or(0);
    (best_offset > 0 && best >= 890 && best >= runner_up + 25).then_some(ScrollMatch {
        offset: best_offset as u32,
        top_trim: top_trim as u32,
        bottom_trim: bottom_trim as u32,
    })
}

/// `vertical_scroll_match`가 찾은 이동량·고정 띠 정보로 `stitched` 아래에 `next`의 새 영역을 이어 붙인다.
/// 반환값은 이어 붙인 뒤 총 높이(px).
pub fn stitch_vertical_scroll(stitched: &mut Vec<u8>, w: u32, h: u32, next: &[u8], m: ScrollMatch) -> u32 {
    let stride = w as usize * 4;
    if stride == 0 {
        return 0;
    }
    if m.offset == 0 {
        return (stitched.len() / stride) as u32;
    }
    let top = m.top_trim as usize;
    let bottom = m.bottom_trim as usize;
    let mid_h = (h as usize).saturating_sub(top + bottom);
    let offset = m.offset as usize;
    if offset >= mid_h || next.len() < (h as usize) * stride {
        return (stitched.len() / stride) as u32;
    }
    // 겹친 부분 가운데에서 이어 붙이면 이전 프레임 아래·다음 프레임 위의 고정 요소가 덜 남고,
    // 상단·하단 고정 띠는 각각 첫 프레임·마지막 프레임에만 한 번씩 남는다.
    let overlap = mid_h - offset;
    let seam = overlap / 2;
    let drop_rows = bottom + (overlap - seam);
    let drop_bytes = (drop_rows * stride).min(stitched.len());
    stitched.truncate(stitched.len() - drop_bytes);
    stitched.extend_from_slice(&next[(top + seam) * stride..(h as usize) * stride]);
    (stitched.len() / stride) as u32
}

#[cfg(test)]
mod custom_capture_tests {
    use super::*;

    /// 2단계 탐색 검증용 전수 탐색 기준 구현.
    fn brute_force_scroll_match(w: u32, h: u32, previous: &[u8], next: &[u8]) -> Option<ScrollMatch> {
        let (w, h) = (w as usize, h as usize);
        if w < 8 || h < 32 || previous.len() != w * h * 4 || previous.len() != next.len() {
            return None;
        }
        if previous == next {
            return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
        }
        const COLS: usize = 24;
        let span_w = (w - w / 8).max(1);
        let xs: Vec<usize> = (0..COLS).map(|col| ((2 * col + 1) * span_w / (COLS * 2)).min(w - 1)).collect();
        let sample_rgb = |pixels: &[u8], x: usize, y: usize| -> [u8; 3] {
            let i = (y * w + x) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let row_same = |y: usize| -> bool {
            let same = xs.iter().filter(|&&x| sample_rgb(previous, x, y).iter().zip(sample_rgb(next, x, y)).all(|(a, b)| a.abs_diff(b) <= 5)).count();
            same >= COLS - 1
        };
        let max_trim = h * 30 / 100;
        let mut top_trim = (0..max_trim).take_while(|&y| row_same(y)).count();
        let mut bottom_trim = (0..max_trim).take_while(|&k| row_same(h - 1 - k)).count();
        let mut mid_h = h.saturating_sub(top_trim + bottom_trim);
        if mid_h < 32 {
            top_trim = 0;
            bottom_trim = 0;
            mid_h = h;
        }
        let min_overlap = (mid_h / 4).max(28);
        if mid_h <= min_overlap {
            return None;
        }
        let max_offset = mid_h - min_overlap;
        let score = |offset: usize| -> usize {
            let overlap = mid_h - offset;
            let mut informative = 0usize;
            let mut identical = 0usize;
            for row in 0..40 {
                let y = (2 * row + 1) * overlap / 80;
                let upper = y.saturating_sub(2);
                let mut matches = 0usize;
                let mut texture = false;
                for &x in &xs {
                    let base = sample_rgb(previous, x, top_trim + y + offset);
                    let curr = sample_rgb(next, x, top_trim + y);
                    if base.iter().zip(curr).all(|(a, b)| a.abs_diff(b) <= 5) {
                        matches += 1;
                    }
                    texture |= base != sample_rgb(previous, x, top_trim + upper + offset) || curr != sample_rgb(next, x, top_trim + upper);
                }
                if texture {
                    informative += 1;
                    identical += matches;
                }
            }
            if informative < 4 {
                return 0;
            }
            identical * 1000 / (informative * COLS)
        };
        let stationary = score(0);
        if stationary >= 970 {
            return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
        }
        let scores: Vec<usize> = (0..=max_offset).map(|o| if o == 0 { stationary } else { score(o) }).collect();
        let (best_offset, best) = scores.iter().copied().enumerate().fold((0, stationary), |acc, (o, v)| if v > acc.1 { (o, v) } else { acc });
        let radius = (mid_h / 64).max(4);
        let runner_up = scores.iter().copied().enumerate().filter(|&(o, _)| o.abs_diff(best_offset) > radius).map(|(_, v)| v).max().unwrap_or(0);
        (best_offset > 0 && best >= 890 && best >= runner_up + 25).then_some(ScrollMatch {
            offset: best_offset as u32,
            top_trim: top_trim as u32,
            bottom_trim: bottom_trim as u32,
        })
    }

    fn random_rows(w: u32, total_h: u32, seed: u64) -> Vec<u8> {
        (0..total_h)
            .flat_map(|y| {
                (0..w).flat_map(move |x| {
                    let h = ((u64::from(y) + seed).wrapping_mul(6364136223846793005) ^ u64::from(x).wrapping_mul(1442695040888963407)).rotate_left(x % 29);
                    let b = h.to_le_bytes();
                    [b[0], b[1], b[2], 255]
                })
            })
            .collect()
    }

    fn slice_rows(img: &[u8], w: u32, y0: u32, h: u32) -> Vec<u8> {
        let stride = w as usize * 4;
        img[y0 as usize * stride..(y0 + h) as usize * stride].to_vec()
    }

    #[test]
    fn polygon_clears_bgra_outside_the_path() {
        let rect = PhysRect::new(-12, 40, 5, 5);
        let mut pixels = vec![255; 5 * 5 * 4];
        mask_polygon(
            &mut pixels,
            rect,
            &[PhysPoint { x: -12, y: 40 }, PhysPoint { x: -8, y: 40 }, PhysPoint { x: -12, y: 44 }],
        );
        assert_eq!(&pixels[..4], &[255; 4]);
        assert_eq!(&pixels[(2 * 5 + 3) * 4..(2 * 5 + 4) * 4], &[0; 4]);
    }

    #[test]
    fn vertical_scroll_finds_unique_overlap_and_rejects_unrelated_frames() {
        let (w, h) = (72, 120);
        let frame = |start: u32, salt: u32| -> Vec<u8> {
            (start..start + h)
                .flat_map(|y| (0..w).flat_map(move |x| {
                    let row = y.wrapping_add(salt).wrapping_mul(2_654_435_761);
                    let value = (row.rotate_left(x % 16) ^ x.wrapping_mul(131)).to_le_bytes();
                    [value[0], value[1], value[2], 255]
                }))
                .collect()
        };
        let first = frame(0, 0);
        assert_eq!(vertical_scroll_offset(w, h, &first, &first), Some(0));
        assert_eq!(vertical_scroll_offset(w, h, &first, &frame(51, 0)), Some(51));
        assert_eq!(vertical_scroll_offset(w, h, &first, &frame(110, 0)), None);
        assert_eq!(vertical_scroll_offset(w, h, &first, &frame(0, 1000)), None);
    }

    #[test]
    fn vertical_scroll_ignores_neighbouring_offsets_as_runner_up() {
        // 행 두 줄씩 같은 무늬(큰 글씨·2× 화면처럼 이웃 오프셋이 거의 같은 점수) — 이웃을 2등으로 세면 거부된다
        let (w, h) = (72, 240);
        let frame = |start: u32| -> Vec<u8> {
            (start..start + h)
                .flat_map(|y| (0..w).flat_map(move |x| {
                    let row = (y / 2).wrapping_mul(2_654_435_761);
                    let value = (row.rotate_left(x % 16) ^ x.wrapping_mul(131)).to_le_bytes();
                    [value[0], value[1], value[2], 255]
                }))
                .collect()
        };
        assert_eq!(vertical_scroll_offset(w, h, &frame(0), &frame(64)), Some(64));
    }

    #[test]
    fn n단계_이어_붙인_결과가_원본_긴_이미지와_바이트_단위로_같다() {
        let (w, view_h) = (96, 220);
        let offsets = [0u32, 43, 96, 151, 200, 273];
        let total_h = offsets.last().unwrap() + view_h;
        let master = random_rows(w, total_h, 777);

        let mut stitched = slice_rows(&master, w, offsets[0], view_h);
        let mut prev = stitched.clone();
        for &y in &offsets[1..] {
            let next = slice_rows(&master, w, y, view_h);
            let m = vertical_scroll_match(w, view_h, &prev, &next).expect("단계 일치");
            let expected_offset = y - (y - m.offset);
            let _ = expected_offset;
            stitch_vertical_scroll(&mut stitched, w, view_h, &next, m);
            prev = next;
        }
        assert_eq!(stitched.len(), master.len());
        assert_eq!(stitched, master);
    }

    #[test]
    fn 고정_헤더와_푸터가_있어도_겹침을_찾고_반복_없이_이어_붙인다() {
        let (w, view_h) = (120, 260);
        let header_h = 36u32;
        let footer_h = 28u32;
        let mid_h = view_h - header_h - footer_h;
        let header = random_rows(w, header_h, 11);
        let footer = random_rows(w, footer_h, 99);
        let content_offsets = [0u32, 57, 118, 179];
        let content_total = content_offsets.last().unwrap() + mid_h;
        let content = random_rows(w, content_total, 42);

        let make_frame = |y: u32| -> Vec<u8> {
            let mut f = Vec::with_capacity((w * view_h * 4) as usize);
            f.extend_from_slice(&header);
            f.extend_from_slice(&slice_rows(&content, w, y, mid_h));
            f.extend_from_slice(&footer);
            f
        };

        let mut stitched = make_frame(content_offsets[0]);
        let mut prev = stitched.clone();
        for (&prev_y, &next_y) in content_offsets.iter().zip(&content_offsets[1..]) {
            let next = make_frame(next_y);
            let m = vertical_scroll_match(w, view_h, &prev, &next).expect("고정 띠 제외 매칭");
            assert_eq!(m, ScrollMatch { offset: next_y - prev_y, top_trim: header_h, bottom_trim: footer_h });
            stitch_vertical_scroll(&mut stitched, w, view_h, &next, m);
            prev = next;
        }

        let mut expected = Vec::new();
        expected.extend_from_slice(&header);
        expected.extend_from_slice(&content);
        expected.extend_from_slice(&footer);
        assert_eq!(stitched, expected, "상단 헤더 1회 + 본문 + 하단 푸터 1회만 남아야 한다");
    }

    #[test]
    fn 커서_깜빡임이나_시계_같은_작은_변화가_있어도_바닥_도달로_끝낸다() {
        let (w, h) = (160, 320);
        let prev = random_rows(w, h, 313);
        let mut next = prev.clone();
        // 가로 약 1.2% 영역(2×8 px 커서 깜빡임)만 반전
        for y in 40..48 {
            for x in 20..22 {
                let i = ((y * w + x) * 4) as usize;
                next[i] ^= 0xFF;
                next[i + 1] ^= 0xFF;
                next[i + 2] ^= 0xFF;
            }
        }
        assert_eq!(vertical_scroll_offset(w, h, &prev, &next), Some(0));
    }

    #[test]
    fn 이단계_거친_정밀_탐색_결과가_전수_탐색과_같고_고해상도에서도_빠르다() {
        // 1) 일반 무작위(홀수/짝수 오프셋)
        let master = random_rows(120, 400, 5);
        for off in [29u32, 64, 97, 133] {
            let a = slice_rows(&master, 120, 0, 200);
            let b = slice_rows(&master, 120, off, 200);
            assert_eq!(vertical_scroll_match(120, 200, &a, &b), brute_force_scroll_match(120, 200, &a, &b));
        }

        // 2) 2배 HiDPI 스타일(2행씩 같음)
        let hidpi: Vec<u8> = (0..400u32)
            .flat_map(|y| (0..80u32).flat_map(move |x| {
                let row = (y / 2).wrapping_mul(2_654_435_761);
                let v = (row.rotate_left(x % 16) ^ x.wrapping_mul(131)).to_le_bytes();
                [v[0], v[1], v[2], 255]
            }))
            .collect();
        let a = slice_rows(&hidpi, 80, 0, 240);
        let b = slice_rows(&hidpi, 80, 67, 240);
        assert_eq!(vertical_scroll_match(80, 240, &a, &b), brute_force_scroll_match(80, 240, &a, &b));

        // 3) 주기적 반복(모호해서 거부되어야 함: 0..40만 다르고 40..240은 주기 40 반복 → offset 40·80 모두 1000점)
        let period = 40u32;
        let rep_pat = random_rows(80, period, 88);
        let mut rep_full = random_rows(80, period, 123);
        for _ in 0..9 {
            rep_full.extend_from_slice(&rep_pat);
        }
        let a = slice_rows(&rep_full, 80, 0, 200);
        let b = slice_rows(&rep_full, 80, 40, 200);
        assert_eq!(vertical_scroll_match(80, 200, &a, &b), None);
        assert_eq!(brute_force_scroll_match(80, 200, &a, &b), None);

        // 4) h=2000 물리 px 대용량 프레임에서 전수 탐색과 동일 결과
        let big = random_rows(400, 2600, 999);
        let a = slice_rows(&big, 400, 0, 2000);
        let b = slice_rows(&big, 400, 543, 2000);
        let m = vertical_scroll_match(400, 2000, &a, &b);
        assert_eq!(m, brute_force_scroll_match(400, 2000, &a, &b));
        assert_eq!(m.map(|x| x.offset), Some(543));
    }
}

/// 캡처 순간의 커서 모양(곧은 알파 BGRA)과 화면 위치(왼쪽 위, 물리 px).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorSprite {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

/// 잘라 낸 이미지(`origin` = 그 범위의 왼쪽 위)에 커서를 알파 합성한다. 범위 밖 부분은 버린다.
pub fn composite_cursor(dst: &mut [u8], dw: u32, dh: u32, origin: (i32, i32), c: &CursorSprite) {
    for cy in 0..c.h as i32 {
        let y = c.y + cy - origin.1;
        if y < 0 || y >= dh as i32 {
            continue;
        }
        for cx in 0..c.w as i32 {
            let x = c.x + cx - origin.0;
            if x < 0 || x >= dw as i32 {
                continue;
            }
            let s = ((cy as u32 * c.w + cx as u32) * 4) as usize;
            let a = c.bgra[s + 3] as u32;
            if a == 0 {
                continue;
            }
            let d = ((y as u32 * dw + x as u32) * 4) as usize;
            for k in 0..3 {
                dst[d + k] = ((c.bgra[s + k] as u32 * a + dst[d + k] as u32 * (255 - a)) / 255) as u8;
            }
            dst[d + 3] = 255;
        }
    }
}

/// 검은 바탕·흰 바탕에 같은 커서를 그린 두 장 → 곧은 알파 BGRA(투명도·그림자 살림).
pub fn alpha_from_two(black: &[u8], white: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; black.len()];
    for ((o, b), w) in out.chunks_exact_mut(4).zip(black.chunks_exact(4)).zip(white.chunks_exact(4)) {
        // 바탕 차이만큼 투명: alpha = 255 - (흰 - 검) (채널 평균)
        let diff = (0..3).map(|k| w[k] as i32 - b[k] as i32).sum::<i32>() / 3;
        let a = (255 - diff).clamp(0, 255) as u32;
        for k in 0..3 {
            // a = 0이면 None → 색 0 그대로(완전 투명)
            if let Some(v) = (b[k] as u32 * 255 + a / 2).checked_div(a) {
                o[k] = v.min(255) as u8;
            }
        }
        o[3] = a as u8;
    }
    out
}

/// 상자 필터로 `max_w×max_h` 안에 들어가게 줄인다(키우지는 않음).
pub fn thumbnail(w: u32, h: u32, bgra: &[u8], max_w: u32, max_h: u32) -> (u32, u32, Vec<u8>) {
    if w == 0 || h == 0 || max_w == 0 || max_h == 0 {
        return (0, 0, Vec::new());
    }
    let Some(src_bytes) = (w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
        return (0, 0, Vec::new());
    };
    if bgra.len() < src_bytes {
        return (0, 0, Vec::new());
    }
    let s = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    let (tw, th) = (((w as f64 * s).round() as u32).max(1), ((h as f64 * s).round() as u32).max(1));
    let Some(dst_bytes) = (tw as usize).checked_mul(th as usize).and_then(|px| px.checked_mul(4)) else {
        return (0, 0, Vec::new());
    };
    let mut out = vec![0u8; dst_bytes];
    for ty in 0..th {
        let (y0, y1) = ((ty * h / th) as usize, (((ty + 1) * h / th).max(ty * h / th + 1)) as usize);
        for tx in 0..tw {
            let (x0, x1) = ((tx * w / tw) as usize, (((tx + 1) * w / tw).max(tx * w / tw + 1)) as usize);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for y in y0..y1.min(h as usize) {
                for x in x0..x1.min(w as usize) {
                    let i = (y * w as usize + x) * 4;
                    for c in 0..4 {
                        acc[c] += bgra[i + c] as u32;
                    }
                    n += 1;
                }
            }
            let o = (ty as usize * tw as usize + tx as usize) * 4;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    (tw, th, out)
}

/// 92% 이상이 한 색(채널마다 ±6)이면 그 색(RGB). 큰 범위는 간격을 두고 본다(50 ms 예산 안).
pub fn uniform_color(w: u32, h: u32, bgra: &[u8]) -> Option<[u8; 3]> {
    let total = (w as usize).checked_mul(h as usize)?;
    let need = total.checked_mul(4)?;
    if total == 0 || bgra.len() < need {
        return None;
    }
    let step = (total / 200_000).max(1);
    let px = |i: usize| [bgra[i * 4 + 2], bgra[i * 4 + 1], bgra[i * 4]];
    // 가운데 픽셀을 기준 후보로, 맞으면 그 색
    let base = px(total / 2);
    let (mut same, mut seen) = (0usize, 0usize);
    let mut i = 0;
    while i < total {
        let p = px(i);
        if (0..3).all(|c| (p[c] as i32 - base[c] as i32).abs() <= 6) {
            same += 1;
        }
        seen += 1;
        i += step;
    }
    (same as f64 >= seen as f64 * 0.92).then_some(base)
}

// ─────────────── 캡처 주석 합성(4.9, R-CAP-28 · B §2.1 "합성 결과 전달 계약") ───────────────

/// 모자이크 칸 크기 한도(물리 px). UI는 논리 6~24 px × 배율을 보낸다(사용자 결정 #1).
pub const MOSAIC_BLOCK_MIN: u32 = 1;
pub const MOSAIC_BLOCK_MAX: u32 = 256;

/// 모자이크 사각형 하나(결과 그림 기준 물리 px — 왼쪽 위 = 고른 범위의 왼쪽 위). 그림 밖 부분은 버린다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MosaicRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// 칸 크기(물리 px). 칸 수 = ceil(w / block) — UI 미리보기(canvasRender.drawMosaic)와 같은 나눔
    pub block: u32,
}

/// 원본 BGRA에 모자이크(칸마다 평균색)를 적용한다(순수 함수). 칸 나눔은 사각형 왼쪽 위 기준이고,
/// 화소 x가 속한 칸 = floor((x − rect.x) × 칸 수 / rect.w)로 UI의 축소→계단 확대와 맞춘다.
/// 평균은 **원본**에서 잰다(겹친 모자이크끼리 서로를 다시 흐리지 않음 — 화면 미리보기와 같음).
/// 사각형 밖 화소는 바꾸지 않는다. 크기가 맞지 않는 버퍼는 그대로 둔다.
pub fn apply_mosaic(bgra: &mut [u8], w: u32, h: u32, rects: &[MosaicRect]) {
    let (wi, hi) = (w as i64, h as i64);
    if rects.is_empty() || bgra.len() as u64 != w as u64 * h as u64 * 4 {
        return;
    }
    // 둘 이상이면 원본을 한 번 떠 둔다(하나면 읽고 나서 쓰므로 필요 없음)
    let source: Option<Vec<u8>> = (rects.len() > 1).then(|| bgra.to_vec());
    for r in rects {
        if r.w <= 0 || r.h <= 0 {
            continue;
        }
        let (rx, ry, rw, rh) = (r.x as i64, r.y as i64, r.w as i64, r.h as i64);
        let x0 = rx.max(0);
        let y0 = ry.max(0);
        let x1 = (rx + rw).min(wi);
        let y1 = (ry + rh).min(hi);
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let block = i64::from(r.block.clamp(MOSAIC_BLOCK_MIN, MOSAIC_BLOCK_MAX));
        let cols = ((rw + block - 1) / block).max(1);
        let rows = ((rh + block - 1) / block).max(1);
        let col_of = |x: i64| (((x - rx) * cols) / rw).clamp(0, cols - 1) as usize;
        let row_of = |y: i64| (((y - ry) * rows) / rh).clamp(0, rows - 1) as usize;
        let mut acc = vec![[0u64; 5]; (cols * rows) as usize];
        {
            let src: &[u8] = source.as_deref().unwrap_or(bgra);
            for y in y0..y1 {
                let row = row_of(y) * cols as usize;
                let base = (y * wi) as usize * 4;
                for x in x0..x1 {
                    let i = base + x as usize * 4;
                    let a = &mut acc[row + col_of(x)];
                    for (sum, &v) in a.iter_mut().zip(&src[i..i + 4]) {
                        *sum += u64::from(v);
                    }
                    a[4] += 1;
                }
            }
        }
        for y in y0..y1 {
            let row = row_of(y) * cols as usize;
            let base = (y * wi) as usize * 4;
            for x in x0..x1 {
                let a = &acc[row + col_of(x)];
                let n = a[4].max(1);
                let i = base + x as usize * 4;
                for (px, &sum) in bgra[i..i + 3].iter_mut().zip(&a[..3]) {
                    *px = ((sum + n / 2) / n) as u8;
                }
                bgra[i + 3] = 255;
            }
        }
    }
}

/// 투명 주석 층(곧은 알파 RGBA — 캔버스 `getImageData` 그대로)을 원본 BGRA 위에 source-over 합성한다(순수 함수).
/// 결과 알파는 255(R-OUT-3). 크기가 맞지 않으면 아무것도 하지 않는다.
pub fn composite_rgba_over_bgra(dst_bgra: &mut [u8], src_rgba: &[u8], w: u32, h: u32) {
    let n = w as u64 * h as u64 * 4;
    if dst_bgra.len() as u64 != n || src_rgba.len() as u64 != n {
        return;
    }
    for (d, s) in dst_bgra.chunks_exact_mut(4).zip(src_rgba.chunks_exact(4)) {
        let a = u32::from(s[3]);
        if a == 0 {
            continue;
        }
        // RGBA → BGRA
        let sc = [s[2], s[1], s[0]];
        if a == 255 {
            d[..3].copy_from_slice(&sc);
        } else {
            for (dc, &s) in d[..3].iter_mut().zip(&sc) {
                *dc = ((u32::from(s) * a + u32::from(*dc) * (255 - a) + 127) / 255) as u8;
            }
        }
        d[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, b: u8, g: u8, r: u8) -> Vec<u8> {
        (0..w * h).flat_map(|_| [b, g, r, 0]).collect()
    }

    #[test]
    fn 두_모니터에_걸친_범위를_한_장으로() {
        let left = solid(4, 4, 10, 20, 30);
        let right = solid(4, 4, 40, 50, 60);
        let frames = [
            FrameRef { bounds: PhysRect::new(0, 0, 4, 4), w: 4, h: 4, bgra: &left },
            FrameRef { bounds: PhysRect::new(4, 0, 4, 4), w: 4, h: 4, bgra: &right },
        ];
        let (w, h, out) = crop(&frames, PhysRect::new(2, 1, 4, 2));
        assert_eq!((w, h), (4, 2));
        assert_eq!(&out[0..4], &[10, 20, 30, 255], "왼쪽 모니터, 알파는 불투명으로");
        assert_eq!(&out[12..16], &[40, 50, 60, 255], "오른쪽 모니터");
        // 모니터 밖은 검정 불투명
        let (_, _, gap) = crop(&frames, PhysRect::new(6, 3, 4, 2));
        let i = (4 + 3) * 4; // 둘째 줄 넷째 칸 = (9,4), 두 모니터 밖
        assert_eq!(&gap[i..i + 4], &[0, 0, 0, 255]);
    }

    #[test]
    fn 썸네일은_비율을_지키고_평균색() {
        let img = solid(400, 100, 0, 0, 200);
        let (w, h, t) = thumbnail(400, 100, &img, 120, 48);
        assert_eq!((w, h), (120, 30));
        assert_eq!(&t[0..3], &[0, 0, 200]);
        assert_eq!(thumbnail(10, 10, &solid(10, 10, 1, 1, 1), 120, 48).0, 10, "키우지 않는다");
    }

    #[test]
    fn 커서는_알파로_합성되고_범위_밖은_버린다() {
        // 검은 바탕 그림 [불투명 흰, 반투명 회색(= 128·128/255), 투명]
        let black = [255, 255, 255, 0, 64, 64, 64, 0, 0, 0, 0, 0];
        let white = [255, 255, 255, 0, 191, 191, 191, 0, 255, 255, 255, 0];
        let a = alpha_from_two(&black, &white);
        assert_eq!(a[3], 255);
        assert!((a[7] as i32 - 128).abs() <= 1);
        assert_eq!(a[11], 0);
        let sprite = CursorSprite { x: 9, y: 10, w: 3, h: 1, bgra: a };
        let mut dst = solid(4, 2, 0, 0, 0);
        composite_cursor(&mut dst, 4, 2, (8, 10), &sprite);
        assert_eq!(&dst[4..8], &[255, 255, 255, 255], "(9,10) → 범위 안 x=1");
        assert!(dst[8] > 50 && dst[8] < 80, "반투명은 섞임");
        assert_eq!(&dst[12..15], &[0, 0, 0], "투명은 그대로");
    }

    #[test]
    fn 단색_판정() {
        let mut img = solid(100, 100, 255, 255, 255);
        assert_eq!(uniform_color(100, 100, &img), Some([255, 255, 255]));
        for i in 0..1000 {
            img[i * 4] = 0; // 10%가 다른 색
        }
        assert_eq!(uniform_color(100, 100, &img), None);
    }

    /// (x, y) 화소 BGRA.
    fn at(img: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    }

    /// 가로 줄무늬: x가 짝수면 검정, 홀수면 흰색(B=G=R).
    fn stripes(w: u32, h: u32) -> Vec<u8> {
        (0..w * h).flat_map(|i| if (i % w) % 2 == 0 { [0, 0, 0, 255] } else { [200, 200, 200, 255] }).collect()
    }

    #[test]
    fn 모자이크_블록_평균_및_경계_클리핑() {
        let (w, h) = (12u32, 6u32);
        let mut img = stripes(w, h);
        let before = img.clone();
        // 칸 4 px: 가로 2칸·세로 1칸(8×4 → 칸마다 검·흰 반반 = 100)
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 2, y: 1, w: 8, h: 4, block: 4 }]);
        for y in 0..h {
            for x in 0..w {
                let inside = (2..10).contains(&x) && (1..5).contains(&y);
                if inside {
                    assert_eq!(at(&img, w, x, y), [100, 100, 100, 255], "안쪽 ({x},{y})는 칸 평균");
                } else {
                    assert_eq!(at(&img, w, x, y), at(&before, w, x, y), "바깥 ({x},{y})은 그대로");
                }
            }
        }
        // 그림 밖으로 나간 사각형: 안쪽 부분만, 평균도 안쪽 화소로만
        let mut img = stripes(w, h);
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 10, y: -3, w: 6, h: 6, block: 6 }]);
        assert_eq!(at(&img, w, 10, 0), [100, 100, 100, 255], "x 10·11만 들어옴 → 검·흰 평균");
        assert_eq!(at(&img, w, 11, 2), [100, 100, 100, 255]);
        assert_eq!(at(&img, w, 9, 0), at(&stripes(w, h), w, 9, 0), "왼쪽 이웃은 그대로");
        assert_eq!(at(&img, w, 10, 3), at(&stripes(w, h), w, 10, 3), "아래로는 y 0..3까지만");
        // 완전히 밖·빈 사각형·크기 틀린 버퍼는 아무 일도 없다
        let mut img = stripes(w, h);
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 40, y: 40, w: 5, h: 5, block: 2 }, MosaicRect { x: 0, y: 0, w: 0, h: 3, block: 2 }]);
        assert_eq!(img, stripes(w, h));
        let mut short = vec![0u8; 8];
        apply_mosaic(&mut short, w, h, &[MosaicRect { x: 0, y: 0, w: 2, h: 2, block: 1 }]);
        assert_eq!(short, vec![0u8; 8]);
    }

    #[test]
    fn 모자이크_칸_수는_올림_나눔이고_겹쳐도_원본_평균() {
        // 10 px 폭을 칸 4 px → 3칸(UI drawMosaic의 ceil(w/block)과 같음), 화소 x의 칸 = floor(x·3/10)
        let (w, h) = (10u32, 1u32);
        let mut img: Vec<u8> = (0..w).flat_map(|x| [x as u8 * 10, 0, 0, 255]).collect();
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 0, y: 0, w: 10, h: 1, block: 4 }]);
        // 칸 0 = x 0..3 (0,10,20,30) → 15, 칸 1 = x 4..6 (40,50,60) → 50, 칸 2 = x 7..9 (70,80,90) → 80
        let blues: Vec<u8> = img.chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(blues, vec![15, 15, 15, 15, 50, 50, 50, 80, 80, 80]);
        // 겹친 두 모자이크: 둘째는 첫째 결과가 아니라 원본에서 평균
        let mut img: Vec<u8> = (0..w).flat_map(|x| [x as u8 * 10, 0, 0, 255]).collect();
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 0, y: 0, w: 10, h: 1, block: 10 }, MosaicRect { x: 0, y: 0, w: 2, h: 1, block: 2 }]);
        assert_eq!(img[0], 5, "둘째(x 0..1) = 원본 0·10의 평균, 첫째 평균(45)이 아님");
        assert_eq!(img[4 * 5], 45, "둘째 밖은 첫째 평균");
    }

    #[test]
    fn 투명_주석_rgba_원본_bgra_알파합성() {
        let (w, h) = (3u32, 1u32);
        // 원본: 파랑 바탕(B=200)
        let mut dst: Vec<u8> = (0..w * h).flat_map(|_| [200, 0, 0, 0]).collect();
        // [불투명 빨강, 형광펜 노랑 알파 0.38(97), 투명]
        let src = [255, 0, 0, 255, 255, 214, 10, 97, 9, 9, 9, 0];
        composite_rgba_over_bgra(&mut dst, &src, w, h);
        assert_eq!(at(&dst, w, 0, 0), [0, 0, 255, 255], "불투명 빨강 펜은 그대로(RGBA → BGRA)");
        // 반투명: c = s·a + d·(1−a), 기대값은 실수로 계산해 1/255 안
        let a = 97.0 / 255.0;
        let expect = [10.0 * a + 200.0 * (1.0 - a), 214.0 * a, 255.0 * a];
        let got = at(&dst, w, 1, 0);
        for k in 0..3 {
            assert!((f64::from(got[k]) - expect[k]).abs() <= 1.0, "채널 {k}: {} vs {:.2}", got[k], expect[k]);
        }
        assert_eq!(got[3], 255, "결과는 불투명");
        assert_eq!(at(&dst, w, 2, 0), [200, 0, 0, 0], "투명 화소는 원본 그대로");
        // 크기가 틀리면 아무것도 안 함
        let mut d2 = vec![1u8; 12];
        composite_rgba_over_bgra(&mut d2, &[0, 0, 0, 255], w, h);
        assert_eq!(d2, vec![1u8; 12]);
    }

    #[test]
    fn 모자이크_사각형은_카멜_json() {
        let r: MosaicRect = serde_json::from_str(r#"{"x":1,"y":-2,"w":30,"h":40,"block":15}"#).unwrap();
        assert_eq!(r, MosaicRect { x: 1, y: -2, w: 30, h: 40, block: 15 });
    }
}

// ───────────── F2 창 캡처: 검은 화면 판정 · 둥근 모서리 (R-WIN-1·3, spikes §1) ─────────────

/// 창 한 장의 화소가 "내용"인지. 문턱값을 두지 않는다 — 어두운 앱(Windows Terminal ≈ 12,12,12)을 잘못 거르지 않게.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blankness {
    /// RGB가 0이 아닌 화소가 하나라도 있다
    Content,
    /// RGB가 모두 정확히 0이고 불투명한 화소가 있다 — 보호 화면(WDA_MONITOR·DRM)이 주는 (0,0,0,255)
    Black,
    /// RGB도 알파도 모두 0 — 그려진 적 없는 표면(화면 밖 창). 비어 있는 그림도 여기
    Unpainted,
}

/// 전수 검사(1080p ≈ 1~2 ms). 내용이 있으면 첫 색 화소에서 바로 끝난다.
pub fn blankness(bgra: &[u8]) -> Blankness {
    let mut any_alpha = false;
    for px in bgra.chunks_exact(4) {
        if px[0] | px[1] | px[2] != 0 {
            return Blankness::Content;
        }
        any_alpha |= px[3] != 0;
    }
    if any_alpha {
        Blankness::Black
    } else {
        Blankness::Unpainted
    }
}

/// 알파를 모두 255로(창 그림의 반투명 배경을 지우고 귀만 깎기 전에 — 사용자 결정: 귀만 투명).
pub fn make_opaque(bgra: &mut [u8]) {
    for px in bgra.chunks_exact_mut(4) {
        px[3] = 255;
    }
}

/// 불투명 화소와 덜 불투명한 화소가 섞였는지(둥근 모서리를 깎은 창 그림) — 이때만 RGBA PNG로 저장·복사한다.
/// 알파가 모두 0인 그림(GDI가 남긴 원본)과 모두 255인 그림은 `false` → 지금처럼 RGB(R-OUT-3).
pub fn has_mixed_alpha(bgra: &[u8]) -> bool {
    let (mut opaque, mut clear) = (false, false);
    for px in bgra.chunks_exact(4) {
        if px[3] == 255 {
            opaque = true;
        } else {
            clear = true;
        }
        if opaque && clear {
            return true;
        }
    }
    false
}

/// 1픽셀이라도 알파가 255보다 작은지(전부 반투명 이미지까지 포함해 투명도 보존 여부 판정).
pub fn has_any_transparency(bgra: &[u8]) -> bool {
    bgra.chunks_exact(4).any(|px| px[3] < 255)
}

/// 보호 콘텐츠처럼 RGB가 모두 0인지(R-WIN-3) — 빈 이미지를 클립보드에 넣지 않는 판정.
pub fn is_all_black(bgra: &[u8]) -> bool {
    blankness(bgra) != Blankness::Content
}

/// Win11 둥근 모서리(반지름 `radius` 물리 px) 바깥 알파를 0으로, 경계는 덮인 넓이만큼 줄인다(곧은 알파 — RGB는 그대로).
/// 반지름이 0이거나 그림보다 크면 손대지 않는다.
pub fn mask_round_corners(bgra: &mut [u8], w: u32, h: u32, radius: u32) {
    if radius == 0 || radius * 2 > w || radius * 2 > h || bgra.len() < (w as usize * h as usize * 4) {
        return;
    }
    let r = radius as f64;
    for cy in 0..radius {
        for cx in 0..radius {
            // 모서리 사각형 안 화소 가운데에서 원 중심까지 — 4×4 표본으로 덮인 비율
            let mut inside = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let dx = r - (cx as f64 + (sx as f64 + 0.5) / 4.0);
                    let dy = r - (cy as f64 + (sy as f64 + 0.5) / 4.0);
                    if dx * dx + dy * dy <= r * r {
                        inside += 1;
                    }
                }
            }
            if inside == 16 {
                continue;
            }
            for (x, y) in [(cx, cy), (w - 1 - cx, cy), (cx, h - 1 - cy), (w - 1 - cx, h - 1 - cy)] {
                let a = &mut bgra[(y as usize * w as usize + x as usize) * 4 + 3];
                *a = (*a as u32 * inside / 16) as u8;
            }
        }
    }
}

#[cfg(test)]
mod window_shot_tests {
    use super::*;

    #[test]
    fn 검은화면_보호콘텐츠_판정_및_둥근모서리_알파마스크() {
        // 보호 화면 = (0,0,0,255) 전부
        let black: Vec<u8> = (0..64).flat_map(|_| [0, 0, 0, 255]).collect();
        assert_eq!(blankness(&black), Blankness::Black);
        assert!(is_all_black(&black));
        // 그려진 적 없는 표면 = 알파까지 0
        assert_eq!(blankness(&vec![0; 256]), Blankness::Unpainted);
        assert_eq!(blankness(&[]), Blankness::Unpainted);
        // 1픽셀이라도 색이 있으면 내용(문턱값 없음: 아주 어두운 1도 내용)
        let mut one = black.clone();
        one[40 * 4 + 1] = 1;
        assert_eq!(blankness(&one), Blankness::Content);
        assert!(!is_all_black(&one));
        // 어두운 터미널 배경(12,12,12)은 내용
        let dark: Vec<u8> = (0..64).flat_map(|_| [12, 12, 12, 255]).collect();
        assert_eq!(blankness(&dark), Blankness::Content);

        // 둥근 모서리: 20×10, 반지름 4 → 네 귀 맨 끝은 투명, 가운데·변 가운데는 그대로
        let (w, h) = (20u32, 10u32);
        let mut img: Vec<u8> = (0..w * h).flat_map(|_| [10, 20, 30, 255]).collect();
        mask_round_corners(&mut img, w, h, 4);
        let a = |x: u32, y: u32| img[((y * w + x) * 4 + 3) as usize];
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
            assert_eq!(a(x, y), 0, "귀 ({x},{y})");
        }
        assert_eq!(a(10, 5), 255, "가운데");
        assert_eq!(a(10, 0), 255, "윗변 가운데");
        assert_eq!(a(0, 5), 255, "왼변 가운데");
        assert_eq!(a(3, 3), 255, "모서리 사각형 안쪽 끝은 원 안");
        let edge = a(1, 1);
        assert!(edge > 0 && edge < 255, "경계는 부드럽게: {edge}");
        assert_eq!(&img[0..3], &[10, 20, 30], "RGB는 그대로");
        // 반지름 0·너무 큰 반지름은 그대로
        let mut same: Vec<u8> = (0..16).flat_map(|_| [1, 1, 1, 255]).collect();
        mask_round_corners(&mut same, 4, 4, 3);
        assert!(same.chunks_exact(4).all(|p| p[3] == 255));
    }
}

/// BGRA → RGB 3바이트 패킹(알파 채널 제거).
pub fn bgra_to_rgb(bgra: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(bgra.len() / 4 * 3);
    for px in bgra.chunks_exact(4) {
        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
    }
    rgb
}

/// BGRA → RGBA 4바이트 패킹.
pub fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(bgra.len());
    for px in bgra.chunks_exact(4) {
        rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    rgba
}

/// straight-alpha BGRA를 흰색(`#FFFFFF`) 바탕에 합성해 RGB 3바이트로 평탄화한다(`B-04` 검은 귀 방지).
pub fn flatten_alpha_white_rgb(bgra: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(bgra.len() / 4 * 3);
    for px in bgra.chunks_exact(4) {
        let a = px[3] as u32;
        if a == 255 {
            rgb.extend_from_slice(&[px[2], px[1], px[0]]);
        } else if a == 0 {
            rgb.extend_from_slice(&[255, 255, 255]);
        } else {
            let inv = 255 - a;
            let r = ((px[2] as u32 * a + 255 * inv + 127) / 255) as u8;
            let g = ((px[1] as u32 * a + 255 * inv + 127) / 255) as u8;
            let b = ((px[0] as u32 * a + 255 * inv + 127) / 255) as u8;
            rgb.extend_from_slice(&[r, g, b]);
        }
    }
    rgb
}

/// Premultiplied alpha 영역 평균 다운스케일러(`B-05` 둥근 모서리 회색/검은 halo 차단).
/// 정수 2×뿐 아니라 Windows 125/150/175% 비정수 HiDPI 배율에서도 정확히 동작한다.
pub fn downscale_premul(w: u32, h: u32, bgra: &[u8], dst_w: u32, dst_h: u32) -> Vec<u8> {
    let Some(src_bytes) = (w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    let Some(dst_bytes) = (dst_w as usize).checked_mul(dst_h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    if w == 0 || h == 0 || dst_w == 0 || dst_h == 0 || bgra.len() < src_bytes {
        return Vec::new();
    }
    if w == dst_w && h == dst_h {
        return bgra[..src_bytes].to_vec();
    }
    let scale_x = w as f64 / dst_w as f64;
    let scale_y = h as f64 / dst_h as f64;
    // 분리형 2패스(가로 -> 세로) box 평균: O(Sx*Sy) -> O(Sx+Sy)
    let Some(horiz_len) = (dst_w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    let mut horiz = vec![0.0f64; horiz_len];
    for sy in 0..h as usize {
        let srow = sy * w as usize * 4;
        let hrow = sy * dst_w as usize * 4;
        for ox in 0..dst_w as usize {
            let sx0 = ox as f64 * scale_x;
            let sx1 = (ox + 1) as f64 * scale_x;
            let ix0 = (sx0.floor() as u32).min(w - 1);
            let ix1 = ((sx1.ceil() as u32).max(ix0 + 1)).min(w);
            let mut sum_wx = 0.0f64;
            let (mut sum_b, mut sum_g, mut sum_r, mut sum_a) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for sx in ix0..ix1 {
                let wx = (sx1.min((sx + 1) as f64) - sx0.max(sx as f64)).max(0.0);
                if wx <= 0.0 {
                    continue;
                }
                let i = srow + sx as usize * 4;
                let a = bgra[i + 3] as f64 / 255.0;
                let aw = a * wx;
                sum_wx += wx;
                sum_a += aw;
                sum_b += bgra[i] as f64 * aw;
                sum_g += bgra[i + 1] as f64 * aw;
                sum_r += bgra[i + 2] as f64 * aw;
            }
            if sum_wx > 0.0 {
                let d = hrow + ox * 4;
                let inv = 1.0 / sum_wx;
                horiz[d] = sum_b * inv;
                horiz[d + 1] = sum_g * inv;
                horiz[d + 2] = sum_r * inv;
                horiz[d + 3] = sum_a * inv;
            }
        }
    }
    let mut out = vec![0u8; dst_bytes];
    for oy in 0..dst_h {
        let sy0 = oy as f64 * scale_y;
        let sy1 = (oy + 1) as f64 * scale_y;
        let iy0 = (sy0.floor() as u32).min(h - 1);
        let iy1 = ((sy1.ceil() as u32).max(iy0 + 1)).min(h);
        for ox in 0..dst_w {
            let mut sum_wy = 0.0f64;
            let (mut sum_b, mut sum_g, mut sum_r, mut sum_aw) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for sy in iy0..iy1 {
                let wy = (sy1.min((sy + 1) as f64) - sy0.max(sy as f64)).max(0.0);
                if wy <= 0.0 {
                    continue;
                }
                let i = (sy as usize * dst_w as usize + ox as usize) * 4;
                sum_wy += wy;
                sum_b += horiz[i] * wy;
                sum_g += horiz[i + 1] * wy;
                sum_r += horiz[i + 2] * wy;
                sum_aw += horiz[i + 3] * wy;
            }
            let di = (oy as usize * dst_w as usize + ox as usize) * 4;
            if sum_wy > 0.0 && sum_aw > 1e-9 {
                out[di] = (sum_b / sum_aw).round().clamp(0.0, 255.0) as u8;
                out[di + 1] = (sum_g / sum_aw).round().clamp(0.0, 255.0) as u8;
                out[di + 2] = (sum_r / sum_aw).round().clamp(0.0, 255.0) as u8;
                out[di + 3] = ((sum_aw / sum_wy) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// 불투명 BGRA 프레임의 부분 사각형(`src_rect`)을 `(dst_w, dst_h)`로 축소한다(Windows 녹화기 GPU 폴백용 `B-01`).
pub fn downscale_opaque_bgra(
    src_w: u32,
    src_h: u32,
    src_stride_bytes: u32,
    bgra: &[u8],
    src_rect: (u32, u32, u32, u32),
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    let (rx, ry, rw, rh) = src_rect;
    let (Some(rx_end), Some(ry_end)) = (rx.checked_add(rw), ry.checked_add(rh)) else {
        return Vec::new();
    };
    if rw == 0 || rh == 0 || dst_w == 0 || dst_h == 0 || rx_end > src_w || ry_end > src_h {
        return Vec::new();
    }
    let stride = src_stride_bytes as usize;
    let Some(min_stride) = (src_w as usize).checked_mul(4) else { return Vec::new() };
    let Some(need) = (ry_end - 1)
        .checked_mul(src_stride_bytes)
        .map(|v| v as usize)
        .and_then(|row| (rx_end as usize).checked_mul(4).and_then(|cols| row.checked_add(cols)))
    else {
        return Vec::new();
    };
    let Some(dst_bytes) = (dst_w as usize).checked_mul(dst_h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    if stride < min_stride || bgra.len() < need {
        return Vec::new();
    }
    let sx_ratio = rw as f64 / dst_w as f64;
    let sy_ratio = rh as f64 / dst_h as f64;
    let mut out = vec![255u8; dst_bytes];
    if rw == dst_w && rh == dst_h {
        let row_bytes = dst_w as usize * 4;
        for y in 0..dst_h as usize {
            let s = (ry as usize + y) * stride + rx as usize * 4;
            let d = y * row_bytes;
            out[d..d + row_bytes].copy_from_slice(&bgra[s..s + row_bytes]);
            for px in out[d..d + row_bytes].chunks_exact_mut(4) {
                px[3] = 255;
            }
        }
        return out;
    }
    let Some(horiz_len) = (dst_w as usize).checked_mul(rh as usize).and_then(|px| px.checked_mul(3)) else {
        return Vec::new();
    };
    let mut horiz = vec![0.0f64; horiz_len];
    for sy in 0..rh {
        let srow = (ry + sy) as usize * stride + rx as usize * 4;
        let hrow = sy as usize * dst_w as usize * 3;
        for ox in 0..dst_w {
            let sx0 = ox as f64 * sx_ratio;
            let sx1 = (ox + 1) as f64 * sx_ratio;
            let ix0 = (sx0.floor() as u32).min(rw - 1);
            let ix1 = ((sx1.ceil() as u32).max(ix0 + 1)).min(rw);
            let mut sum_wx = 0.0f64;
            let (mut sb, mut sg, mut sr) = (0.0f64, 0.0f64, 0.0f64);
            for sx in ix0..ix1 {
                let wx = (sx1.min((sx + 1) as f64) - sx0.max(sx as f64)).max(0.0);
                if wx <= 0.0 {
                    continue;
                }
                let i = srow + sx as usize * 4;
                sum_wx += wx;
                sb += bgra[i] as f64 * wx;
                sg += bgra[i + 1] as f64 * wx;
                sr += bgra[i + 2] as f64 * wx;
            }
            if sum_wx > 0.0 {
                let d = hrow + ox as usize * 3;
                let inv = 1.0 / sum_wx;
                horiz[d] = sb * inv;
                horiz[d + 1] = sg * inv;
                horiz[d + 2] = sr * inv;
            }
        }
    }
    for oy in 0..dst_h {
        let sy0 = oy as f64 * sy_ratio;
        let sy1 = (oy + 1) as f64 * sy_ratio;
        let iy0 = (sy0.floor() as u32).min(rh - 1);
        let iy1 = ((sy1.ceil() as u32).max(iy0 + 1)).min(rh);
        for ox in 0..dst_w {
            let mut sum_wy = 0.0f64;
            let (mut sb, mut sg, mut sr) = (0.0f64, 0.0f64, 0.0f64);
            for sy in iy0..iy1 {
                let wy = (sy1.min((sy + 1) as f64) - sy0.max(sy as f64)).max(0.0);
                if wy <= 0.0 {
                    continue;
                }
                let i = (sy as usize * dst_w as usize + ox as usize) * 3;
                sum_wy += wy;
                sb += horiz[i] * wy;
                sg += horiz[i + 1] * wy;
                sr += horiz[i + 2] * wy;
            }
            if sum_wy > 0.0 {
                let di = (oy as usize * dst_w as usize + ox as usize) * 4;
                out[di] = (sb / sum_wy).round().clamp(0.0, 255.0) as u8;
                out[di + 1] = (sg / sum_wy).round().clamp(0.0, 255.0) as u8;
                out[di + 2] = (sr / sum_wy).round().clamp(0.0, 255.0) as u8;
                out[di + 3] = 255;
            }
        }
    }
    out
}

#[cfg(test)]
mod alpha_tests {
    use super::*;

    #[test]
    fn 귀만_투명한_그림만_알파가_섞였다고_본다() {
        let mut img: Vec<u8> = (0..100).flat_map(|_| [9, 9, 9, 128]).collect();
        assert!(!has_mixed_alpha(&img), "모두 반투명 = 섞이지 않음");
        assert!(has_any_transparency(&img), "모두 반투명도 알파 보존 대상");
        make_opaque(&mut img);
        assert!(!has_mixed_alpha(&img), "모두 불투명 = RGB");
        assert!(!has_any_transparency(&img));
        mask_round_corners(&mut img, 10, 10, 3);
        assert!(has_mixed_alpha(&img), "귀만 깎음 = RGBA");
        assert!(has_any_transparency(&img));
        assert!(!has_mixed_alpha(&[0; 400]), "GDI 원본(알파 0) = RGB");
        assert!(has_any_transparency(&[0, 0, 0, 128, 0, 0, 0, 128]), "전부 반투명도 투명 보존 대상");
        assert!(has_any_transparency(&[0, 0, 0, 255, 1, 2, 3, 254]));
        assert!(!has_any_transparency(&[0, 0, 0, 255, 1, 2, 3, 255]));
        assert!(!has_any_transparency(&[]));
    }

    #[test]
    fn 알파_평탄화와_premul_다운스케일_halo_방지() {
        // B-04: 투명 검은 픽셀([0,0,0,0]) + 반투명 파란 픽셀([255,0,0,128]) → 흰색 바탕 합성
        let bgra = vec![0, 0, 0, 0, 255, 0, 0, 128, 10, 20, 30, 255];
        let rgb = flatten_alpha_white_rgb(&bgra);
        assert_eq!(&rgb[0..3], &[255, 255, 255], "투명 모서리는 순백");
        assert_eq!(rgb[3], 127, "반투명 R=0 + 흰색");
        assert_eq!(rgb[5], 255, "반투명 B=255 + 흰색");
        assert_eq!(&rgb[6..9], &[30, 20, 10], "불투명 픽셀 그대로");

        // B-05: [0,0,0,0] 3개 + [255,255,255,255] 1개를 2x2→1x1 축소 시 RGB 255 유지(회색 127 halo 없음)
        let block = vec![
            0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 255, 255, 255, 255,
        ];
        let scaled = downscale_premul(2, 2, &block, 1, 1);
        assert_eq!(scaled, vec![255, 255, 255, 64]);

        // Windows 1.5x 비정수 배율: 300x150 → 200x100
        let src: Vec<u8> = (0..300 * 150).flat_map(|_| [40, 80, 120, 255]).collect();
        let non_int = downscale_premul(300, 150, &src, 200, 100);
        assert_eq!(non_int.len(), 200 * 100 * 4);
        assert_eq!(&non_int[0..4], &[40, 80, 120, 255]);
    }
}
