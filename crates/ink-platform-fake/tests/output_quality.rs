//! 출력 포맷·화질·배율·비동기 저장 레이스·Save As 스냅숏·녹화 상한 통합 회귀 테스트(`B-04`~`B-15`, `SIM-1`~`SIM-10`).

use ink_app::capture::{AnnotatedCommit, CommitMeta};
use ink_app::{CaptureInput, FileSink, InkService, WindowShot};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::output::{ImageFormat, ImageQuality, SaveImageOverride, ScaleMode};
use ink_domain::recording::RecTarget;
use ink_domain::shortcuts::Platform;
use ink_platform_fake::FakeWorld;
use serde_json::json;
use std::sync::Arc;

fn hdpi_world() -> FakeWorld {
    let w = FakeWorld::new();
    let m0 = Monitor {
        id: 0,
        bounds: PhysRect::new(0, 0, 3840, 2160),
        work: PhysRect::new(0, 0, 3840, 2080),
        scale: 2.0,
        primary: true,
    };
    let m1 = Monitor {
        id: 1,
        bounds: PhysRect::new(3840, 0, 1920, 1080),
        work: PhysRect::new(3840, 0, 1920, 1040),
        scale: 1.0,
        primary: false,
    };
    let mut scr = w.screen.0.lock().unwrap();
    scr.layout = MonitorLayout::new(vec![m0, m1]);
    scr.cursor = PhysPoint { x: 200, y: 200 };
    scr.frames = Some(vec![
        ink_app::Frame {
            monitor_id: 0,
            width: 3840,
            height: 2160,
            bgra: Arc::new(vec![42; 3840 * 2160 * 4]),
        },
        ink_app::Frame {
            monitor_id: 1,
            width: 1920,
            height: 1080,
            bgra: Arc::new(vec![84; 1920 * 1080 * 4]),
        },
    ]);
    drop(scr);
    w
}

#[test]
fn sim2_sim3_고배율_1x_축소와_혼합dpi_원본유지_및_f2_1x_이중축소_방지() {
    let w = hdpi_world();
    let mut s = InkService::new(w.ports(), Platform::Mac, "test");
    s.start();
    s.update_setting("output.format", &json!("jpg"));
    s.update_setting("output.scaleMode", &json!("logical1x"));
    s.update_setting("capture.result", &json!("save"));

    // 1) 단일 2.0x 모니터 F1 저장 → 1/2 논리 크기로 저장 + can_scale_1x = true
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 500, y: 300 });
    s.capture_input(CaptureInput::Up { x: 500, y: 300, button: 0 });
    s.capture_input(CaptureInput::Command { name: "save".into() });
    let d = w.desk.0.lock().unwrap();
    assert_eq!(d.saved[0].2, 200);
    assert_eq!(d.saved[0].3, 100);
    assert_eq!(d.saved_opts[0].format, ImageFormat::Jpg);
    drop(d);
    let toast = w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert!(toast.can_scale_1x);

    // 2) 2.0x + 1.0x 혼합 DPI 횡단 캡처 → logical1x여도 원본 크기 유지
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 3740, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 3940, y: 200 });
    s.capture_input(CaptureInput::Up { x: 3940, y: 200, button: 0 });
    s.capture_input(CaptureInput::Command { name: "save".into() });
    let d = w.desk.0.lock().unwrap();
    assert_eq!((d.saved[1].2, d.saved[1].3), (200, 100));
    assert!(d.saved_opts[1].spans_mixed_dpi);
    drop(d);
    assert_eq!(w.last_capture_toast().unwrap().scale_mode.as_deref(), Some("native"));

    // 3) macOS F2 창 캡처가 2x 창을 1x 픽셀(800x600 대신 400x300)로 반환해도 이중 축소(200x150) 금지
    {
        let mut scr = w.screen.0.lock().unwrap();
        scr.windows[0].rect = PhysRect::new(100, 100, 800, 600);
        scr.window_shots.insert(
            1,
            Ok(WindowShot {
                width: 400,
                height: 300,
                bgra: (0..400 * 300).flat_map(|_| [200, 200, 200, 255]).collect(),
                method: "sck",
                corner_radius: 10,
                effective_scale: None,
            }),
        );
    }
    w.probe.0.lock().unwrap().foreground = Some(1);
    s.on_hotkey("active");
    let d = w.desk.0.lock().unwrap();
    assert_eq!((d.saved[2].2, d.saved[2].3), (400, 300), "1x 실제 픽셀은 이중 축소하지 않는다");
    assert!(d.saved_opts[2].has_alpha, "둥근 모서리 알파 표시 유지");
}

#[test]
fn sim4_b07_주석_있을때와_주석_취소_0개일때_모두_save_with_옵션_보존() {
    let w = hdpi_world();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();

    // 1) 주석 1개 이상일 때 SaveWith(Jpg, Compact, Native)
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 300, y: 260 });
    s.capture_input(CaptureInput::Up { x: 300, y: 260, button: 0 });
    s.capture_annotations_with_data(1, 0, 1, None);
    s.capture_input(CaptureInput::SaveWith {
        opts: SaveImageOverride {
            format: Some(ImageFormat::Jpg),
            quality: Some(ImageQuality::Compact),
            scale_mode: Some(ScaleMode::Native),
        },
    });
    let req = w.overlay.0.lock().unwrap().commit_requests.pop().unwrap();
    s.capture_commit_annotated(AnnotatedCommit {
        meta: CommitMeta {
            session: req.session,
            seq: req.seq,
            action: req.action,
            monitor_id: Some(0),
            w: 200,
            h: 160,
            mosaics: vec![],
            failed: false,
            attribution: None,
        },
        overlay: vec![0; 200 * 160 * 4],
    });
    {
        let d = w.desk.0.lock().unwrap();
        assert_eq!(d.saved_opts[0].format, ImageFormat::Jpg);
        assert_eq!(d.saved_opts[0].quality, ImageQuality::Compact);
    }

    // 2) 주석 부탁 직전 주석이 0개가 되어 commit_plain 분기로 돌아가도 SaveWith 옵션 유지
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 300, y: 260 });
    s.capture_input(CaptureInput::Up { x: 300, y: 260, button: 0 });
    s.capture_annotations_with_data(2, 0, 1, None);
    s.capture_input(CaptureInput::SaveWith {
        opts: SaveImageOverride {
            format: Some(ImageFormat::Webp),
            quality: Some(ImageQuality::Sharp),
            scale_mode: Some(ScaleMode::Logical1x),
        },
    });
    s.capture_annotations_with_data(2, 0, 0, None);
    let d = w.desk.0.lock().unwrap();
    assert_eq!(d.saved_opts[1].format, ImageFormat::Webp);
    assert_eq!(d.saved_opts[1].quality, ImageQuality::Sharp);
    assert_eq!((d.saved[1].2, d.saved[1].3), (100, 80));
}

#[test]
fn sim6_sim9_sim10_비동기_레이스_save_as스냅숏_닫힌토스트미부활_연속클릭합치기() {
    let w = hdpi_world();
    w.notifier.0.lock().unwrap().defer_image_saves = true;
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();

    // 1) F1 캡처 A (복사 → 토스트 #1)
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 500, y: 300 });
    s.capture_input(CaptureInput::Up { x: 500, y: 300, button: 0 });
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    let toast1_id = w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap().id;

    // SIM-10a: 같은 옵션으로 토스트 저장 2연속 클릭 → 티켓 1개만 발급(coalesce)
    s.save_last_for(
        Some(toast1_id),
        Some(SaveImageOverride {
            format: Some(ImageFormat::Jpg),
            quality: Some(ImageQuality::Balanced),
            scale_mode: None,
        }),
    );
    s.save_last_for(
        Some(toast1_id),
        Some(SaveImageOverride {
            format: Some(ImageFormat::Jpg),
            quality: Some(ImageQuality::Balanced),
            scale_mode: None,
        }),
    );
    assert_eq!(w.notifier.0.lock().unwrap().deferred_image_saves.len(), 1);

    // SIM-10b: 저장 도중 사용자가 토스트 닫기 → 뒤늦게 워커 완료 시 파일 메타는 반영하되 닫힌 카드 부활 금지
    let toasts_before = w.notifier.0.lock().unwrap().capture_toasts.len();
    s.clear_capture_toast(Some(toast1_id));
    let t1 = w.notifier.0.lock().unwrap().deferred_image_saves.pop().unwrap();
    let res1 = w.desk.clone().save_image(&t1.folder, &t1.stem, t1.w, t1.h, &t1.bgra, &t1.opts, t1.date_dir.as_deref());
    s.complete_image_save(t1, res1);
    assert_eq!(w.notifier.0.lock().unwrap().capture_toasts.len(), toasts_before, "닫힌 카드는 부활하지 않는다");
    assert!(s.last_saved_path().is_some(), "파일 저장 경로는 갱신된다");

    // 2) SIM-9 (B-15): Save As 티켓 스냅숏 후 새 F2 캡처 B가 도착해도 A의 스냅숏 픽셀을 저장한다
    {
        let mut scr = w.screen.0.lock().unwrap();
        scr.window_shots.insert(
            1,
            Ok(WindowShot {
                width: 200,
                height: 150,
                bgra: (0..200 * 150).flat_map(|_| [11, 22, 33, 255]).collect(),
                method: "wgc",
                corner_radius: 0,
                effective_scale: None,
            }),
        );
    }
    w.probe.0.lock().unwrap().foreground = Some(1);
    s.on_hotkey("active"); // 캡처 A' (bgra = 11,22,33)
    let toast_a_id = w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap().id;
    let ink_app::capture::SaveAsRequest { ticket: ticket_a, file_name: suggested_a, .. } = s
        .begin_save_last_as(
            Some(toast_a_id),
            Some(SaveImageOverride {
                format: Some(ImageFormat::Webp),
                quality: Some(ImageQuality::Compact),
                scale_mode: Some(ScaleMode::Native),
            }),
        )
        .expect("Save As 티켓 발급");
    assert!(suggested_a.ends_with(".webp"), "선택한 포맷이 Save As 제안 확장자에 반영돼야 한다: {suggested_a}");
    assert_eq!(ticket_a.opts.format, ImageFormat::Webp);
    assert_eq!(&ticket_a.bgra[0..4], &[11, 22, 33, 255]);

    // 대화상자 열린 동안 새 F2 캡처 B (save 설정 + defer 중이라 토스트 A'가 아직 화면에 남아있고 cap.last만 B로 바뀜) 도착
    s.update_setting("capture.quickResult", &json!("save"));
    {
        let mut scr = w.screen.0.lock().unwrap();
        scr.window_shots.insert(
            1,
            Ok(WindowShot {
                width: 300,
                height: 200,
                bgra: (0..300 * 200).flat_map(|_| [99, 88, 77, 255]).collect(),
                method: "wgc",
                corner_radius: 0,
                effective_scale: None,
            }),
        );
    }
    s.on_hotkey("active");
    // 이 시점에 토스트 A'의 ID로 다시 save_last_for / begin_save_last_as를 호출해도 B를 저장하지 않는다.
    let before_reqs = w.notifier.0.lock().unwrap().deferred_image_saves.len();
    s.save_last_for(Some(toast_a_id), None);
    assert_eq!(w.notifier.0.lock().unwrap().deferred_image_saves.len(), before_reqs, "새 캡처 뒤 이전 토스트 클릭은 차단");
    assert!(s.begin_save_last_as(Some(toast_a_id), None).is_none(), "이전 토스트 ID는 새 캡처로 Save As 티켓을 못 만든다");

    let res_a = w.desk.clone().save_image_to_path("/tmp/shot_a.jpg", ticket_a.w, ticket_a.h, &ticket_a.bgra, &ticket_a.opts);
    s.complete_image_save(ticket_a, res_a);
    let d = w.desk.0.lock().unwrap();
    let saved_a = d.saved_bgra.last().unwrap();
    assert_eq!(&saved_a[0..4], &[11, 22, 33, 255], "B가 아니라 스냅숏 A 픽셀이 저장돼야 한다");
}

#[test]
fn sim7_f3_녹화_화질과_최대해상도_적용() {
    let w = hdpi_world();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    w.install_recorder(&mut s);
    s.update_setting("record.quality", &json!("compact"));
    s.update_setting("record.maxResolution", &json!("1080p"));

    let lay = w.screen.0.lock().unwrap().layout.clone();
    s.start_recording(
        RecTarget::Monitor {
            monitor_id: 0,
            rect: PhysRect::new(0, 0, 3840, 2160),
        },
        &lay,
    );
    let started = w.recorder.0.lock().unwrap().started.pop().unwrap();
    assert_eq!(started.video_size, (1920, 1080));
    assert_eq!(started.bitrate, 3_110_400);
    assert_eq!(s.state().recording.width, 1920);
    assert_eq!(s.state().recording.height, 1080);
}

#[test]
fn capture_can_save_jpg_and_webp_with_resolution_presets() {
    let world = FakeWorld::new();
    let mut app = InkService::new(world.ports(), Platform::Win, "test");
    app.start();
    assert!(app.update_setting("capture.result", &json!("save")).ok);
    assert!(app.update_setting("output.format", &json!("webp")).ok);
    assert!(app.update_setting("output.quality", &json!("sharp")).ok);
    assert!(app.update_setting("output.scaleMode", &json!("max1920")).ok);
    app.start_quick("desktop");

    let bounds = world.screen.0.lock().unwrap().layout.virtual_bounds();
    let factor = (1920.0 / f64::from(bounds.w.max(bounds.h))).min(1.0);
    let desk = world.desk.0.lock().unwrap();
    assert_eq!(desk.saved_opts[0].format, ImageFormat::Webp);
    assert_eq!(desk.saved_opts[0].quality, ImageQuality::Sharp);
    assert_eq!((desk.saved[0].2, desk.saved[0].3), ((f64::from(bounds.w) * factor).round() as u32, (f64::from(bounds.h) * factor).round() as u32));
    drop(desk);

    app.save_last_for(None, Some(SaveImageOverride {
        format: Some(ImageFormat::Jpg),
        quality: Some(ImageQuality::Compact),
        scale_mode: Some(ScaleMode::Half),
    }));
    let desk = world.desk.0.lock().unwrap();
    assert_eq!(desk.saved_opts[1].format, ImageFormat::Jpg);
    assert_eq!((desk.saved[1].2, desk.saved[1].3), ((bounds.w as u32).div_ceil(2), (bounds.h as u32).div_ceil(2)));
}

#[test]
fn 일회성_저장_뒤_복사해도_결과_카드의_해상도와_옵션이_원본으로_되돌아가지_않는다() {
    use ink_app::CaptureToastKind;

    let world = hdpi_world();
    let mut app = InkService::new(world.ports(), Platform::Mac, "test");
    app.start();

    // 1) F1 캡처(600×400) 복사 → 결과 카드에서 Half(300×200)·Sharp·Webp로 일회성 저장
    app.on_hotkey("region");
    app.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    app.capture_input(CaptureInput::Move { x: 700, y: 500 });
    app.capture_input(CaptureInput::Up { x: 700, y: 500, button: 0 });
    app.capture_input(CaptureInput::Command { name: "copy".into() });
    let toast1 = world.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert_eq!((toast1.width, toast1.height), (600, 400));

    app.save_last_for(
        Some(toast1.id),
        Some(SaveImageOverride {
            format: Some(ImageFormat::Webp),
            quality: Some(ImageQuality::Sharp),
            scale_mode: Some(ScaleMode::Half),
        }),
    );
    let toast_saved = world.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert_eq!(toast_saved.kind, CaptureToastKind::Both);
    assert_eq!((toast_saved.width, toast_saved.height), (300, 200));
    assert_eq!(toast_saved.scale_mode.as_deref(), Some("half"));
    assert_eq!(toast_saved.quality.as_deref(), Some("sharp"));
    assert_eq!(toast_saved.format.as_deref(), Some("webp"));

    // 이어서 copy_last()를 다시 호출해도 저장 크기·배율 모드가 원본(600×400·native)으로 되돌아가지 않아야 한다.
    app.copy_last();
    let toast_copied_again = world.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert_eq!(toast_copied_again.kind, CaptureToastKind::Both);
    assert_eq!((toast_copied_again.width, toast_copied_again.height), (300, 200));
    assert_eq!(toast_copied_again.scale_mode.as_deref(), Some("half"));
    assert_eq!(toast_copied_again.quality.as_deref(), Some("sharp"));

    // 2) SaveWith(Max1920)로 처음부터 저장 → 이어서 copy_last() 해도 Max1920 크기 유지
    app.on_hotkey("region");
    app.capture_input(CaptureInput::Down { x: 0, y: 0, button: 0 });
    app.capture_input(CaptureInput::Move { x: 3840, y: 2160 });
    app.capture_input(CaptureInput::Up { x: 3840, y: 2160, button: 0 });
    app.capture_input(CaptureInput::SaveWith {
        opts: SaveImageOverride {
            format: Some(ImageFormat::Jpg),
            quality: Some(ImageQuality::Compact),
            scale_mode: Some(ScaleMode::Max1920),
        },
    });
    let toast_sw = world.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert_eq!((toast_sw.width, toast_sw.height), (1920, 1080));
    assert_eq!(toast_sw.scale_mode.as_deref(), Some("max1920"));

    app.copy_last();
    let toast_sw_copy = world.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert_eq!(toast_sw_copy.kind, CaptureToastKind::Both);
    assert_eq!((toast_sw_copy.width, toast_sw_copy.height), (1920, 1080));
    assert_eq!(toast_sw_copy.scale_mode.as_deref(), Some("max1920"));
    assert_eq!(toast_sw_copy.quality.as_deref(), Some("compact"));

    // 3) 핀 저장(pin_save)에서도 output.scaleMode = half가 결과 카드 크기에 일치해야 한다
    assert!(app.update_setting("output.scaleMode", &json!("half")).ok);
    app.on_hotkey("region");
    app.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    app.capture_input(CaptureInput::Move { x: 500, y: 300 });
    app.capture_input(CaptureInput::Up { x: 500, y: 300, button: 0 });
    app.capture_input(CaptureInput::Command { name: "pin".into() });
    app.pin_save(1);
    let toast_pin = world.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert_eq!((toast_pin.width, toast_pin.height), (200, 100));
    assert_eq!(toast_pin.scale_mode.as_deref(), Some("half"));
}

#[test]
fn 초대형_창의_저장_제안과_예약은_png를_쓴다() {
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().window_shots.insert(1, Ok(WindowShot {
        width: 16400, height: 8, bgra: vec![255; 16400 * 8 * 4], method: "wgc",
        corner_radius: 0, effective_scale: None,
    }));
    w.probe.0.lock().unwrap().foreground = Some(1);
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s.update_setting("output.format", &json!("webp"));
    s.on_hotkey("active");
    assert!(s.last_save_suggestion().unwrap().1.ends_with(".png"));
    assert_eq!(s.begin_save_last_as(None, None).unwrap().ticket.opts.format, ImageFormat::Png);
}

/// 영역 캡처 → 복사 → 프리뷰 카드 [파일로 저장].
fn region_copy_then_save(s: &mut InkService) {
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 500, y: 300 });
    s.capture_input(CaptureInput::Up { x: 500, y: 300, button: 0 });
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    s.save_last();
}

#[test]
fn v1_new_04_자동_저장_일련번호는_잠금_안에서_파일을_확인하지_않고_저장_워커가_같은_이름을_건너뛴다() {
    use std::collections::HashSet;

    // 저장 워커 흉내: 이름 잠금 안에서 같은 이름을 건너뛰어 정하고, 쓴 이름을 디스크에 남긴다
    fn worker(w: &FakeWorld, t: &mut ink_app::ImageSaveTicket, disk: &mut HashSet<String>) -> Result<ink_app::SavedFile, String> {
        let ext = t.seq.as_ref().expect("자동 저장은 일련번호 사양을 싣는다").ext.clone();
        t.resolve_seq(|name| disk.contains(name));
        disk.insert(format!("{}.{ext}", t.stem));
        w.desk.clone().save_image(&t.folder, &t.stem, t.w, t.h, &t.bgra, &t.opts, t.date_dir.as_deref())
    }

    // 1) 저장 워커 경로: 메인(서비스 잠금 안)은 번호만 예약하고 파일 존재를 한 번도 묻지 않는다
    let w = hdpi_world();
    w.notifier.0.lock().unwrap().defer_image_saves = true;
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    assert!(s.update_setting("output.template", &json!("shot-{n}")).ok);
    region_copy_then_save(&mut s);
    region_copy_then_save(&mut s);
    assert_eq!(w.desk.0.lock().unwrap().exists_checks, 0, "잠금 안에서 파일 존재 확인(최대 1,000회)을 하지 않는다");
    let mut tickets = std::mem::take(&mut w.notifier.0.lock().unwrap().deferred_image_saves);
    assert_eq!(tickets.len(), 2);
    let mut b = tickets.pop().unwrap();
    let mut a = tickets.pop().unwrap();
    assert_eq!((a.stem.as_str(), b.stem.as_str()), ("shot-1", "shot-2"), "예약 번호로 먼저 이름을 붙여 둔다");
    let ext = a.seq.as_ref().unwrap().ext.clone();
    let mut disk: HashSet<String> = (1..=5).map(|n| format!("shot-{n}.{ext}")).collect();
    let res_a = worker(&w, &mut a, &mut disk);
    assert_eq!(a.stem, "shot-6", "있는 이름(1~5)을 건너뛴다");
    s.complete_image_save(a, res_a);
    let res_b = worker(&w, &mut b, &mut disk);
    assert_eq!(b.stem, "shot-7", "앞 저장이 막 쓴 이름도 건너뛴다");
    s.complete_image_save(b, res_b);
    region_copy_then_save(&mut s);
    let c = w.notifier.0.lock().unwrap().deferred_image_saves.pop().unwrap();
    assert_eq!(c.stem, "shot-8", "워커가 고른 번호 뒤에서 이어 예약한다");
    assert_eq!(w.desk.0.lock().unwrap().exists_checks, 0);
    let saved: Vec<String> = w.desk.0.lock().unwrap().saved.iter().map(|x| x.1.clone()).collect();
    assert_eq!(saved, vec!["shot-6".to_string(), "shot-7".to_string()]);

    // 2) 저장 워커가 없으면(동기 폴백) 예전처럼 그 자리에서 같은 이름을 건너뛴다
    let w = hdpi_world();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    assert!(s.update_setting("output.template", &json!("shot-{n}")).ok);
    region_copy_then_save(&mut s);
    let ext = w.desk.0.lock().unwrap().saved_opts[0].format.ext().to_string();
    w.desk.0.lock().unwrap().existing_names = (2..=4).map(|n| format!("shot-{n}.{ext}")).collect();
    region_copy_then_save(&mut s);
    region_copy_then_save(&mut s);
    let d = w.desk.0.lock().unwrap();
    let saved: Vec<&str> = d.saved.iter().map(|x| x.1.as_str()).collect();
    assert_eq!(saved, vec!["shot-1", "shot-5", "shot-6"]);
    assert!(d.exists_checks > 0, "동기 폴백은 그 자리에서 확인한다");
}

/// 캡처 종류별 「이미지 파일 저장 시」: F1(영역)·빠른 캡처는 각자 직접 설정을 쓰고, 빈 항목·꺼진 묶음·핀은 「파일·저장」 값을 쓴다.
#[test]
fn 캡처별_이미지_파일_저장_설정이_f1과_빠른_캡처에_따로_적용된다() {
    let w = hdpi_world();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    for (k, v) in [
        ("output.format", json!("png")),
        ("output.quality", json!("compact")),
        ("output.scaleMode", json!("native")),
        ("capture.result", json!("save")),
        ("capture.quickResult", json!("save")),
        ("capture.outputCustom", json!(true)),
        ("capture.format", json!("jpg")),
        ("capture.quality", json!("sharp")),
        ("capture.quickOutputCustom", json!(true)),
        ("capture.quickFormat", json!("webp")),
        ("capture.quickScaleMode", json!("half")),
    ] {
        assert!(s.update_setting(k, &v).ok, "{k}");
    }
    let drag = |s: &mut InkService| {
        s.on_hotkey("region");
        s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
        s.capture_input(CaptureInput::Move { x: 500, y: 300 });
        s.capture_input(CaptureInput::Up { x: 500, y: 300, button: 0 });
    };

    // 1) F1 영역 저장 = 영역 묶음(JPG·선명), 비운 해상도는 「파일·저장」 값(원본)
    drag(&mut s);
    s.capture_input(CaptureInput::Command { name: "save".into() });
    {
        let d = w.desk.0.lock().unwrap();
        assert_eq!(d.saved.len(), 1);
        let o = &d.saved_opts[0];
        assert_eq!((o.format, o.quality, o.scale_mode), (ImageFormat::Jpg, ImageQuality::Sharp, ScaleMode::Native));
        assert_eq!((d.saved[0].2, d.saved[0].3), (400, 200));
    }
    let toast = w.last_capture_toast().unwrap();
    assert_eq!((toast.format.as_deref(), toast.quality.as_deref()), (Some("jpg"), Some("sharp")));

    // 2) 빠른 캡처(화면 전체) = 빠른 캡처 묶음(WebP·50%), 비운 화질은 「파일·저장」 값(가볍게)
    s.on_hotkey("window");
    {
        let d = w.desk.0.lock().unwrap();
        assert_eq!(d.saved.len(), 2);
        let o = &d.saved_opts[1];
        assert_eq!((o.format, o.quality, o.scale_mode), (ImageFormat::Webp, ImageQuality::Compact, ScaleMode::Half));
        assert_eq!((d.saved[1].2, d.saved[1].3), (1920, 1080));
    }
    let toast = w.last_capture_toast().unwrap();
    assert_eq!((toast.format.as_deref(), toast.scale_mode.as_deref()), (Some("webp"), Some("half")));

    // 3) F1 화면의 빠른 저장(Ctrl+Alt+S)은 폴더만 빠른 캡처 것을 쓰고 형식은 누른 키(F1) 쪽
    drag(&mut s);
    s.capture_input(CaptureInput::Key { key: "s".into(), code: "KeyS".into(), ctrl: true, shift: false, alt: true, meta: false });
    assert_eq!(w.desk.0.lock().unwrap().saved_opts[2].format, ImageFormat::Jpg);

    // 4) 빠른 캡처를 활성 창으로 바꿔도 빠른 캡처 묶음
    {
        let mut scr = w.screen.0.lock().unwrap();
        scr.windows[0].rect = PhysRect::new(100, 100, 800, 600);
        scr.window_shots.insert(
            1,
            Ok(WindowShot {
                width: 800,
                height: 600,
                bgra: vec![120; 800 * 600 * 4],
                method: "wgc",
                corner_radius: 0,
                effective_scale: None,
            }),
        );
    }
    w.probe.0.lock().unwrap().foreground = Some(1);
    assert!(s.update_setting("capture.quickMode", &json!("active")).ok);
    s.on_hotkey("window");
    assert_eq!(w.desk.0.lock().unwrap().saved_opts[3].format, ImageFormat::Webp);

    // 5) 영역 묶음을 「기본값」으로 돌리면 「파일·저장」 값(PNG), 고른 값은 남아 다시 켜면 돌아온다
    assert!(s.update_setting("capture.outputCustom", &json!(false)).ok);
    drag(&mut s);
    s.capture_input(CaptureInput::Command { name: "save".into() });
    assert_eq!(w.desk.0.lock().unwrap().saved_opts[4].format, ImageFormat::Png);
    assert!(s.update_setting("capture.outputCustom", &json!(true)).ok);
    drag(&mut s);
    s.capture_input(CaptureInput::Command { name: "save".into() });
    assert_eq!(w.desk.0.lock().unwrap().saved_opts[5].format, ImageFormat::Jpg);
}

/// 핀 저장과 클립보드 복사는 캡처별 설정과 무관하다(핀 = 「파일·저장」 값, 복사 = 원본 크기).
#[test]
fn 캡처별_이미지_파일_저장_설정은_핀_저장과_복사에_쓰지_않는다() {
    let w = hdpi_world();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    for (k, v) in [
        ("output.format", json!("png")),
        ("capture.result", json!("copy")),
        ("capture.outputCustom", json!(true)),
        ("capture.format", json!("jpg")),
        ("capture.scaleMode", json!("half")),
    ] {
        assert!(s.update_setting(k, &v).ok, "{k}");
    }
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 500, y: 300 });
    s.capture_input(CaptureInput::Up { x: 500, y: 300, button: 0 });
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    {
        let d = w.desk.0.lock().unwrap();
        assert!(d.saved.is_empty(), "복사만 하면 파일을 만들지 않는다");
        assert_eq!(d.images.last().copied(), Some((400, 200)), "복사는 해상도 설정과 무관하게 원본 크기");
    }

    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 500, y: 300 });
    s.capture_input(CaptureInput::Up { x: 500, y: 300, button: 0 });
    s.capture_input(CaptureInput::Command { name: "pin".into() });
    let pin_id = w.pins.0.lock().unwrap().open.keys().next_back().copied().expect("핀이 열려야 한다");
    s.pin_save(pin_id);
    let d = w.desk.0.lock().unwrap();
    assert_eq!(d.saved_opts.last().map(|o| (o.format, o.scale_mode)), Some((ImageFormat::Png, ScaleMode::Native)));
}
