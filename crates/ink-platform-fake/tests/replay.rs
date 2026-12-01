//! 스냅숏 재생 시험(08 §5.2): 합성 사례로 틀을 확인하고, `bench/recog/cases`의 실제 사례가 기준선 아래로
//! 떨어지지 않는지 본다(사례는 시험 문서 화면에서만 뜬다).

use ink_app::case::{Case, CaseMonitor, CasePoint, CASE_SCHEMA};
use ink_app::{CaptureInput, Frame, InkService};
use ink_domain::geometry::{Monitor, PhysPoint, PhysRect};
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::RawWindow;
use ink_platform_fake::replay::{self, Loaded};
use std::path::PathBuf;
use std::sync::Arc;

const PANEL: PhysRect = PhysRect::new(100, 120, 400, 300);
const BUTTON: PhysRect = PhysRect::new(150, 200, 120, 36);

/// 800×600: 바탕(어두운 파랑) 위 흰 창, 그 안 회색 판, 그 안 짙은 단추. 접근성 정보 없음(V만).
fn synthetic() -> Loaded {
    let (w, h) = (800u32, 600u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut fill = |r: PhysRect, c: u8| {
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let o = ((y as u32 * w + x as u32) * 4) as usize;
                px[o..o + 4].copy_from_slice(&[c, c, c, 255]);
            }
        }
    };
    fill(PhysRect::new(0, 0, 800, 600), 60);
    fill(PhysRect::new(50, 50, 700, 500), 250);
    fill(PANEL, 215);
    fill(BUTTON, 140);
    let mon = Monitor { id: 0, bounds: PhysRect::new(0, 0, 800, 600), work: PhysRect::new(0, 0, 800, 560), scale: 1.0, primary: true };
    let case = Case {
        schema: CASE_SCHEMA,
        id: "synthetic-panel".into(),
        note: "합성: 창 > 판 > 단추".into(),
        monitors: vec![CaseMonitor { monitor: mon, frame: Case::frame_name("synthetic-panel", 0) }],
        cursor: PhysPoint { x: 10, y: 10 },
        windows: vec![RawWindow { handle: 1, pid: 99, exe: "testapp.exe".into(), class: "TestWindow".into(), rect: PhysRect::new(50, 50, 700, 500), visible: true, ..Default::default() }],
        elements: Default::default(),
        children: Default::default(),
        self_surfaces: Default::default(),
        self_dom: Default::default(),
        points: vec![
            CasePoint { at: PhysPoint { x: 210, y: 218 }, truth: BUTTON, label: "단추".into() },
            CasePoint { at: PhysPoint { x: 420, y: 380 }, truth: PANEL, label: "판".into() },
        ],
    };
    Loaded { case, frames: vec![Frame { monitor_id: 0, width: w, height: h, bgra: Arc::new(px) }] }
}

#[test]
fn 합성_사례는_v만으로_단추와_판을_찾는다() {
    let l = synthetic();
    let scores = replay::score(&l);
    let button = &scores[0];
    assert!(button.top1(), "단추는 첫 강조: {button:?}");
    assert_eq!(button.edge_err, Some(0));
    let panel = &scores[1];
    assert!(panel.top3(), "판은 휠 2칸 안: {panel:?}");
    let sum = replay::summarize(&scores);
    assert_eq!(sum.points, 2);
    assert!(sum.top3 >= 1.0);
    let csv = replay::to_csv(&scores);
    assert!(csv.lines().count() == 3 && csv.contains("\"단추\""), "{csv}");
}

#[test]
fn 같은_입력이면_같은_결과() {
    let l = synthetic();
    let a = replay::score(&l);
    let b = replay::score(&l);
    let pick = |v: &[replay::PointScore]| v.iter().map(|s| (s.first, s.steps, s.edge_err)).collect::<Vec<_>>();
    assert_eq!(pick(&a), pick(&b));
}

#[test]
fn 사례는_쓰고_읽어도_같다() {
    let l = synthetic();
    let dir = std::env::temp_dir().join(format!("screen-ink-case-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    replay::save(&dir, &l.case, &l.frames).unwrap();
    let back = replay::load(&dir.join("synthetic-panel.json")).unwrap();
    assert_eq!(back.case, l.case);
    assert_eq!(back.frames[0].bgra, l.frames[0].bgra, "무손실");
    assert_eq!(replay::cases_in(&dir), vec![dir.join("synthetic-panel.json")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `bench/recog/cases/*.json` 전부 재생 — `baseline.json`(사례 id → Top-1 맞힌 점 수)보다 떨어지면 실패.
#[test]
fn 저장소_사례가_기준선_아래로_떨어지지_않는다() {
    let dir: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "bench", "recog", "cases"].iter().collect();
    let files = replay::cases_in(&dir);
    let mut baseline: std::collections::BTreeMap<String, usize> =
        serde_json::from_slice(&std::fs::read(dir.join("baseline.json")).expect("기준선 읽기")).expect("사례별 정답 수");
    assert!(!baseline.is_empty(), "저장소 기준선이 비었어요");
    let mut all = Vec::new();
    for f in files {
        let l = replay::load(&f).unwrap();
        let want = baseline.remove(&l.case.id).expect("기준선에 없는 사례 또는 중복 ID");
        assert!(!l.case.points.is_empty(), "{}: 정답 점이 없어요", l.case.id);
        for p in &l.case.points {
            assert!(p.truth.contains(p.at) && l.case.monitors.iter().any(|m| m.monitor.bounds.contains(p.at)), "{}: 잘못된 정답 점 {}", l.case.id, p.label);
        }
        let scores = replay::score(&l);
        let top1 = scores.iter().filter(|s| s.top1()).count();
        assert!(top1 >= want, "{}: Top-1 {top1} < 기준선 {want}", l.case.id);
        all.extend(scores);
    }
    assert!(baseline.is_empty(), "재생하지 못한 기준선 사례: {:?}", baseline.keys());
    eprintln!("{:?}", replay::summarize(&all));
}

/// 사람 정답 도구: 앱에서 확정하면 그 범위를 정답으로 사례가 써지고, 다시 돌리면 같은 것을 고른다.
#[test]
fn 확정하면_사례가_써지고_재생하면_맞는다() {
    let l = synthetic();
    let w = replay::world(&l);
    let dir = std::env::temp_dir().join(format!("screen-ink-dump-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s.set_case_dir(Some(dir.to_string_lossy().into_owned()));
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Move { x: 220, y: 218 });
    s.capture_input(CaptureInput::Move { x: 210, y: 218 });
    s.capture_input(CaptureInput::Key { key: "Enter".into(), code: "Enter".into(), ctrl: false, shift: false, alt: false, meta: false });
    let files = replay::cases_in(&dir);
    assert_eq!(files.len(), 1, "확정 한 번 = 사례 하나");
    let back = replay::load(&files[0]).unwrap();
    assert_eq!(back.case.points[0].truth, BUTTON);
    assert_eq!(back.case.points[0].at, PhysPoint { x: 210, y: 218 });
    assert!(back.case.windows.iter().all(|w| w.pid != std::process::id()), "우리 창은 빼고 뜬다");
    assert!(replay::score(&back)[0].top1());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn 새_장면_폴더는_기준선_없이_보고만_낸다() {
    let dir = std::env::temp_dir().join(format!("screen-ink-holdout-eval-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    assert!(replay::evaluate_dir(&dir, false, &[]).is_err(), "빈 폴더는 오류");

    let l = synthetic();
    replay::save(&dir, &l.case, &l.frames).unwrap();
    std::fs::write(dir.join("README.md"), "# holdout\n").unwrap();

    let report = replay::evaluate_dir(&dir, false, &[]).unwrap();
    assert_eq!(report.cases.len(), 1);
    assert_eq!(report.cases[0].id, "synthetic-panel");
    assert_eq!(report.summary.points, 2);
    assert!(report.summary.top3 >= 1.0);
    assert!(report.summary.p95_ms >= 0.0);

    let filtered = replay::evaluate_dir(&dir, true, &["synthetic".into()]).unwrap();
    assert_eq!(filtered.summary.points, 2);

    assert!(replay::evaluate_dir(&dir, false, &["missing-case".into()]).is_err());

    // 사례 ID 중복 차단
    let dup = dir.join("dup.json");
    let raw = std::fs::read_to_string(dir.join("synthetic-panel.json")).unwrap();
    std::fs::write(&dup, raw).unwrap();
    assert!(replay::evaluate_dir(&dir, false, &[]).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recog_replay_바이너리_holdout_실행() {
    let base = std::env::temp_dir().join(format!("screen-ink-holdout-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let empty_dir = base.join("empty");
    let ho_dir = base.join("holdout");
    let csv_path = base.join("out.csv");
    std::fs::create_dir_all(&empty_dir).unwrap();

    let bin = env!("CARGO_BIN_EXE_recog-replay");

    // 1) 빈 holdout 폴더는 안내와 함께 종료 코드 1
    let empty_out = std::process::Command::new(bin).args(["--holdout"]).arg(&empty_dir).output().unwrap();
    assert!(!empty_out.status.success());
    let stderr = String::from_utf8_lossy(&empty_out.stderr);
    assert!(stderr.contains("새 장면(hold-out)"), "stderr: {stderr}");

    // 2) 맞히는 점 1개(BUTTON) + 빗나가는 점 1개(흰 바탕 위 존재하지 않는 사각형) → Top-1 50.0%
    let mut l = synthetic();
    l.case.id = "ho-synth".into();
    l.case.monitors[0].frame = Case::frame_name("ho-synth", 0);
    l.case.points = vec![
        CasePoint { at: PhysPoint { x: 210, y: 218 }, truth: BUTTON, label: "맞는 단추".into() },
        CasePoint { at: PhysPoint { x: 640, y: 470 }, truth: PhysRect::new(615, 455, 50, 30), label: "없는 상자".into() },
    ];
    replay::save(&ho_dir, &l.case, &l.frames).unwrap();

    let ok_out = std::process::Command::new(bin).arg("--holdout").arg(&ho_dir).arg(&csv_path).args(["--min-top1", "50"]).output().unwrap();
    assert!(ok_out.status.success(), "stderr: {}", String::from_utf8_lossy(&ok_out.stderr));
    let stdout = String::from_utf8_lossy(&ok_out.stdout);
    assert!(stdout.contains("전체 (새 장면): 점 2  Top-1 50.0%"), "stdout: {stdout}");
    assert!(stdout.contains("판정: Top-1 50.0% ≥ 50.0% — 통과"), "stdout: {stdout}");
    assert!(csv_path.exists());

    // 3) --no-csv + --min-top1 80 미달 검증
    let fail_out = std::process::Command::new(bin).arg("--holdout").arg(&ho_dir).args(["--no-csv", "--min-top1", "80"]).output().unwrap();
    assert!(!fail_out.status.success());
    let fail_stdout = String::from_utf8_lossy(&fail_out.stdout);
    assert!(fail_stdout.contains("판정: Top-1 50.0% < 80.0% — 미달"), "stdout: {fail_stdout}");

    // 4) --holdout-dir 로 임의 새 장면 폴더 지정 실행(위치 인자 없이 --holdout-dir 만으로 동작)
    let dir_out = std::process::Command::new(bin)
        .args(["--holdout-dir"])
        .arg(&ho_dir)
        .args(["--no-csv", "--min-top1", "50"])
        .output()
        .unwrap();
    assert!(dir_out.status.success(), "stderr: {}", String::from_utf8_lossy(&dir_out.stderr));
    let dir_stdout = String::from_utf8_lossy(&dir_out.stdout);
    assert!(dir_stdout.contains("전체 (새 장면): 점 2  Top-1 50.0%"), "stdout: {dir_stdout}");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn 저장소_holdout_폴더가_기준선과_분리되어_있다() {
    let root: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", ".."].iter().collect();
    let cases = root.join(replay::CASES_REL_DIR);
    let holdout = root.join(replay::HOLDOUT_REL_DIR);
    assert_ne!(cases, holdout);
    assert!(holdout.join("README.md").is_file(), "holdout README.md가 있어야 해요");
}

fn fill_solid(px: &mut [u8], stride: u32, r: PhysRect, bgr: [u8; 3]) {
    for y in r.y.max(0)..r.bottom() {
        for x in r.x.max(0)..r.right() {
            let o = ((y as u32 * stride + x as u32) * 4) as usize;
            if o + 4 <= px.len() {
                px[o] = bgr[0];
                px[o + 1] = bgr[1];
                px[o + 2] = bgr[2];
                px[o + 3] = 255;
            }
        }
    }
}

fn stroke_box(px: &mut [u8], stride: u32, r: PhysRect, thick: i32, bgr: [u8; 3]) {
    fill_solid(px, stride, PhysRect::new(r.x, r.y, r.w, thick), bgr);
    fill_solid(px, stride, PhysRect::new(r.x, r.bottom() - thick, r.w, thick), bgr);
    fill_solid(px, stride, PhysRect::new(r.x, r.y, thick, r.h), bgr);
    fill_solid(px, stride, PhysRect::new(r.right() - thick, r.y, thick, r.h), bgr);
}

#[test]
fn rb21_self_window_8_hitzones_and_zero_uia() {
    use ink_domain::snapshot::{SelfDomNode, SelfSemanticRole, SurfaceRecord, SurfaceRole};
    let (w, h) = (1280u32, 800u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let win = PhysRect::new(150, 60, 980, 680);
    let header = PhysRect::new(150, 60, 220, 64);
    let sidebar = PhysRect::new(150, 60, 220, 680);
    let main_p = PhysRect::new(370, 60, 760, 680);
    let nav1 = PhysRect::new(162, 140, 196, 36);
    let spacer = PhysRect::new(162, 180, 196, 400);
    let card = PhysRect::new(402, 140, 696, 200);
    let row = PhysRect::new(418, 160, 664, 52);
    let toggle = PhysRect::new(1000, 172, 48, 28);

    fill_solid(&mut px, w, PhysRect::new(0, 0, w as i32, h as i32), [50, 48, 45]);
    fill_solid(&mut px, w, win, [246, 245, 243]);
    fill_solid(&mut px, w, sidebar, [238, 236, 233]);
    fill_solid(&mut px, w, nav1, [224, 222, 218]);
    fill_solid(&mut px, w, card, [255, 255, 255]);
    stroke_box(&mut px, w, card, 1, [215, 213, 210]);
    fill_solid(&mut px, w, toggle, [255, 110, 40]);

    let mon = Monitor { id: 0, bounds: PhysRect::new(0, 0, w as i32, h as i32), work: PhysRect::new(0, 0, w as i32, h as i32), scale: 1.0, primary: true };
    let self_handle = 101u64;
    let infra_handle = 102u64;
    let own_pid = std::process::id();
    let sd_nodes = vec![
        SelfDomNode { rect: win, role: SelfSemanticRole::WindowRoot, interactive: false, split_axis: None, depth: 0, stable_id: 1 },
        SelfDomNode { rect: header, role: SelfSemanticRole::TitleHeader, interactive: false, split_axis: None, depth: 1, stable_id: 2 },
        SelfDomNode { rect: sidebar, role: SelfSemanticRole::SidebarPanel, interactive: false, split_axis: Some(1), depth: 1, stable_id: 3 },
        SelfDomNode { rect: main_p, role: SelfSemanticRole::MainPanel, interactive: false, split_axis: Some(1), depth: 1, stable_id: 4 },
        SelfDomNode { rect: nav1, role: SelfSemanticRole::NavItem, interactive: true, split_axis: None, depth: 2, stable_id: 5 },
        SelfDomNode { rect: spacer, role: SelfSemanticRole::Spacer, interactive: false, split_axis: None, depth: 2, stable_id: 6 },
        SelfDomNode { rect: card, role: SelfSemanticRole::CardGroup, interactive: false, split_axis: None, depth: 2, stable_id: 7 },
        SelfDomNode { rect: row, role: SelfSemanticRole::RowItem, interactive: false, split_axis: None, depth: 3, stable_id: 8 },
        SelfDomNode { rect: toggle, role: SelfSemanticRole::InteractiveControl, interactive: true, split_axis: None, depth: 4, stable_id: 9 },
    ];
    let mut self_dom = std::collections::BTreeMap::new();
    self_dom.insert(self_handle, sd_nodes);
    let points = vec![
        CasePoint { at: PhysPoint { x: 152, y: 400 }, truth: win, label: "rim".into() },
        CasePoint { at: PhysPoint { x: 650, y: 68 }, truth: win, label: "header_pad".into() },
        CasePoint { at: PhysPoint { x: 260, y: 90 }, truth: win, label: "brand_header".into() },
        CasePoint { at: PhysPoint { x: 370, y: 400 }, truth: win, label: "split_sash".into() },
        CasePoint { at: PhysPoint { x: 240, y: 300 }, truth: sidebar, label: "sidebar_spacer".into() },
        CasePoint { at: PhysPoint { x: 850, y: 500 }, truth: main_p, label: "main_empty".into() },
        CasePoint { at: PhysPoint { x: 700, y: 145 }, truth: card, label: "card_gap".into() },
        CasePoint { at: PhysPoint { x: 600, y: 186 }, truth: row, label: "row_body".into() },
        CasePoint { at: PhysPoint { x: 1024, y: 186 }, truth: toggle, label: "toggle".into() },
        CasePoint { at: PhysPoint { x: 240, y: 158 }, truth: nav1, label: "nav_item".into() },
    ];
    let case = Case {
        schema: CASE_SCHEMA,
        id: "rb21-synth".into(),
        note: "RB-21 self window 8 hitzones + zero UIA".into(),
        monitors: vec![CaseMonitor { monitor: mon, frame: Case::frame_name("rb21-synth", 0) }],
        cursor: PhysPoint { x: 10, y: 10 },
        windows: vec![
            RawWindow { handle: infra_handle, pid: own_pid, exe: "screen-ink.exe".into(), class: "CaptureInfra".into(), rect: PhysRect::new(0, 0, w as i32, h as i32), visible: true, ..Default::default() },
            RawWindow { handle: self_handle, pid: own_pid, exe: "screen-ink.exe".into(), class: "SettingsWindow".into(), rect: win, visible: true, ..Default::default() },
        ],
        elements: Default::default(),
        children: Default::default(),
        self_surfaces: vec![
            SurfaceRecord { handle: infra_handle, label: "ink-overlay-0".into(), role: SurfaceRole::CaptureInfra, content_bounds: None, effective_exclude: true, geometry_rev: 0 },
            SurfaceRecord { handle: self_handle, label: "ink-settings".into(), role: SurfaceRole::UserSettings, content_bounds: Some(win), effective_exclude: false, geometry_rev: 1 },
        ],
        self_dom,
        points,
    };
    let loaded = Loaded { case, frames: vec![Frame { monitor_id: 0, width: w, height: h, bgra: Arc::new(px) }] };
    let world = replay::world(&loaded);
    let scores = replay::score(&loaded);
    let summary = replay::summarize(&scores);
    assert!(summary.top1 >= 0.95, "RB-21 Top-1={} < 0.95: {scores:?}", summary.top1);
    assert!((summary.top3 - 1.0).abs() < 1e-6, "RB-21 Top-3={} < 1.0: {scores:?}", summary.top3);

    // 자체 창 호버 시 UIA(ElementSource::request) 호출이 0회여야 한다.
    let mut s = InkService::new(world.ports(), Platform::Win, "test");
    s.start();
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Move { x: 240, y: 158 });
    s.capture_input(CaptureInput::Move { x: 1024, y: 186 });
    let reqs = world.elements.0.lock().unwrap().requested.clone();
    assert!(!reqs.contains(&self_handle), "self_handle({self_handle})에 UIA 요청이 발생하면 안 됩니다: {reqs:?}");
}

#[test]
fn rb22_low_contrast_vision_ablation() {
    // SelfDOM 비활성화 상태에서 저대비(ΔL≈8 / 1px hairline) 분할 패널·컨트롤 W+V 성능 검증
    let (w, h) = (1000u32, 700u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let win = PhysRect::new(80, 60, 840, 580);
    let left_panel = PhysRect::new(80, 60, 240, 580);
    let right_panel = PhysRect::new(320, 60, 600, 580);
    let card = PhysRect::new(360, 120, 520, 180);
    let ctl = PhysRect::new(720, 180, 120, 36);

    fill_solid(&mut px, w, PhysRect::new(0, 0, w as i32, h as i32), [40, 42, 46]);
    fill_solid(&mut px, w, left_panel, [238, 238, 236]);
    fill_solid(&mut px, w, right_panel, [247, 246, 244]); // ΔL ≈ 8..9 + 아래 1px 헤어라인 분할선
    fill_solid(&mut px, w, PhysRect::new(319, 60, 2, 580), [212, 210, 208]);
    fill_solid(&mut px, w, card, [255, 255, 255]);
    stroke_box(&mut px, w, card, 1, [205, 205, 205]);
    fill_solid(&mut px, w, ctl, [242, 240, 236]);
    stroke_box(&mut px, w, ctl, 2, [150, 150, 150]);

    let mon = Monitor { id: 0, bounds: PhysRect::new(0, 0, w as i32, h as i32), work: PhysRect::new(0, 0, w as i32, h as i32), scale: 1.0, primary: true };
    let case = Case {
        schema: CASE_SCHEMA,
        id: "rb22-vision".into(),
        note: "RB-22 SelfDOM OFF low-contrast W+V ablation".into(),
        monitors: vec![CaseMonitor { monitor: mon, frame: Case::frame_name("rb22-vision", 0) }],
        cursor: PhysPoint { x: 10, y: 10 },
        windows: vec![RawWindow { handle: 201, pid: 9001, exe: "settings.exe".into(), class: "AppWin".into(), rect: win, visible: true, ..Default::default() }],
        elements: Default::default(),
        children: Default::default(),
        self_surfaces: Default::default(),
        self_dom: Default::default(),
        points: vec![
            CasePoint { at: PhysPoint { x: 200, y: 350 }, truth: left_panel, label: "low_contrast_sidebar".into() },
            CasePoint { at: PhysPoint { x: 600, y: 450 }, truth: right_panel, label: "low_contrast_main".into() },
            CasePoint { at: PhysPoint { x: 520, y: 210 }, truth: card, label: "hairline_card".into() },
            CasePoint { at: PhysPoint { x: 780, y: 198 }, truth: ctl, label: "bordered_ctrl".into() },
        ],
    };
    let loaded = Loaded { case, frames: vec![Frame { monitor_id: 0, width: w, height: h, bgra: Arc::new(px) }] };
    let scores = replay::score(&loaded);
    let summary = replay::summarize(&scores);
    assert!(summary.top1 >= 0.90, "RB-22 W+V Top-1={} < 0.90: {scores:?}", summary.top1);
    assert!(summary.top3 >= 0.98, "RB-22 W+V Top-3={} < 0.98: {scores:?}", summary.top3);
}

#[test]
fn rb23_multi_occlusion_shift_union_and_hysteresis() {
    use ink_domain::geometry::{MonitorLayout, PhysPoint as Pt};
    use ink_domain::recog::{build_chain, Control, ElementCand, Evidence, NodeKind};
    use ink_domain::selection::{Button, Context, Effect, Input, Key, Selector};
    use ink_domain::magnet::Edges;

    // 10개 앞 창(> 기존 상한 8개)에 L자로 가려진 뒷 창 본문 패널을 정확히 보이는 부분으로 절단
    let back_win = PhysRect::new(100, 100, 700, 500);
    let mut occluders = vec![
        PhysRect::new(500, 80, 340, 260),
        PhysRect::new(80, 420, 420, 220),
    ];
    for i in 0..8 {
        occluders.push(PhysRect::new(820 + i * 20, 50, 16, 16));
    }
    let els = [ElementCand { rect: back_win, control: Control::Pane, from_msaa: false }];
    let ev = Evidence {
        point: Pt { x: 250, y: 250 },
        window: Some(back_win),
        children: &[],
        elements: &els,
        vision: &[],
        monitor: PhysRect::new(0, 0, 1920, 1080),
        virtual_bounds: PhysRect::new(0, 0, 1920, 1080),
        occluders: &occluders,
        support: None,
        snap: None,
    };
    let chain = build_chain(&ev);
    let pane_node = chain.iter().find(|n| n.kind == NodeKind::Element(Control::Pane)).unwrap();
    assert!(occluders[0].intersect(&pane_node.rect).is_none() && pane_node.rect.right() <= 500, "앞 창1을 피해 크롭해야 함: {:?}", pane_node.rect);

    // 경계 1px 흔들림 히스테리시스(0회 플립) + Shift+Click 결합 + Ctrl+Z 복원
    struct MultiCtx { toggle_hovered: bool }
    impl Context for MultiCtx {
        fn chain_at(&mut self, p: Pt, _elements: bool) -> (Vec<ink_domain::recog::Node>, Option<u64>) {
            let side = PhysRect::new(100, 100, 200, 600);
            let main = PhysRect::new(300, 100, 600, 600);
            let btn = PhysRect::new(120, 200, 160, 40);
            let mut v = Vec::new();
            if self.toggle_hovered && btn.contains(p) {
                v.push(ink_domain::recog::Node { rect: btn, kind: NodeKind::Element(ink_domain::recog::Control::Group), score: 0.78, sources: ink_domain::recog::src::A, hidden_container: false });
            }
            if side.contains(p) {
                v.push(ink_domain::recog::Node { rect: side, kind: NodeKind::Element(ink_domain::recog::Control::Pane), score: 0.76, sources: ink_domain::recog::src::A, hidden_container: false });
            } else if main.contains(p) {
                v.push(ink_domain::recog::Node { rect: main, kind: NodeKind::Element(ink_domain::recog::Control::Pane), score: 0.85, sources: ink_domain::recog::src::A, hidden_container: false });
            }
            v.push(ink_domain::recog::Node { rect: PhysRect::new(100, 100, 800, 600), kind: NodeKind::Window, score: 0.7, sources: ink_domain::recog::src::W, hidden_container: false });
            v.push(ink_domain::recog::Node { rect: PhysRect::new(0, 0, 1920, 1080), kind: NodeKind::Monitor, score: 0.0, sources: 0, hidden_container: false });
            (v, Some(1))
        }
        fn edges(&mut self, _around: Pt) -> Edges { Edges::default() }
        fn monitor_at(&self, _p: Pt) -> PhysRect { PhysRect::new(0, 0, 1920, 1080) }
        fn virtual_bounds(&self) -> PhysRect { PhysRect::new(0, 0, 1920, 1080) }
        fn scale_at(&self, _p: Pt) -> f64 { 1.0 }
        fn history(&self) -> Vec<PhysRect> { Vec::new() }
        fn alt_down(&self) -> bool { false }
    }
    let _ = MonitorLayout::new(vec![Monitor { id: 0, bounds: PhysRect::new(0, 0, 1920, 1080), work: PhysRect::new(0, 0, 1920, 1080), scale: 1.0, primary: true }]);
    let mut ctx = MultiCtx { toggle_hovered: false };
    let mut sel = Selector::new(Pt { x: 110, y: 150 }, &ctx);
    sel.handle(Input::Move(Pt { x: 200, y: 210 }), &mut ctx);
    let r_side = PhysRect::new(100, 100, 200, 600);
    assert_eq!(sel.rect(), Some(r_side));

    // 경계에서 1px 이동 + 0.02 점수 차 → 히스테리시스로 0회 플립
    ctx.toggle_hovered = true;
    assert_eq!(sel.handle(Input::Move(Pt { x: 201, y: 210 }), &mut ctx), Effect::None);
    assert_eq!(sel.rect(), Some(r_side));

    // 사이드바 확정 후 오른쪽 본문 Shift+Click → 합집합(100,100,800,600), Ctrl+Z → 복원
    sel.handle(Input::Down(Pt { x: 200, y: 210 }, Button::Left), &mut ctx);
    sel.handle(Input::Up(Pt { x: 200, y: 210 }, Button::Left), &mut ctx);
    sel.handle(Input::DownWithMods { point: Pt { x: 600, y: 300 }, button: Button::Left, alt: Some(false), shift: Some(true) }, &mut ctx);
    sel.handle(Input::UpWithMods { point: Pt { x: 600, y: 300 }, button: Button::Left, alt: Some(false), shift: Some(true) }, &mut ctx);
    assert_eq!(sel.rect(), Some(PhysRect::new(100, 100, 800, 600)));
    assert_eq!(sel.handle(Input::Key(Key { key: "z".into(), code: "KeyZ".into(), ctrl: true, ..Default::default() }), &mut ctx), Effect::Redraw);
    assert_eq!(sel.rect(), Some(r_side));
}
