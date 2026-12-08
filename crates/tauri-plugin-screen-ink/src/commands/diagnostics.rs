use crate::export::today;
use crate::{telemetry, tr_for, Ink};
use ink_app::{IslandEvent, IslandKind};
use tauri::{AppHandle, Manager, Runtime};

/// 마지막으로 저장한 문제 보고용 기록 zip(저장 섬 [폴더 열기]가 선택해 연다).
pub(crate) static LAST_DIAG_ZIP: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
pub(crate) const ACTION_DIAG_OPEN_FOLDER: &str = "diag.openFolder";

// ───────────────────────── 문제 보고용 기록 묶기(R2-DIAG-1) ─────────────────────────

pub(crate) mod diag {
    use ink_domain::geometry::MonitorLayout;
    use ink_domain::i18n::Lang;
    use ink_domain::package::InstallChannel;
    use serde_json::{json, Value};
    use std::io::Read;
    use std::path::Path;

    const MAX_LOG_BYTES_PER_FILE: usize = 2 * 1024 * 1024;
    const MAX_LOG_FILES: usize = 5;

    pub(crate) struct DiagInput<'a> {
        pub version: &'a str,
        pub channel: InstallChannel,
        pub lang: Lang,
        pub layout: &'a MonitorLayout,
        pub exported_settings: &'a Value,
        pub include_shortcuts: bool,
        pub logs: &'a [String],
        pub date: &'a str,
    }

    pub(crate) fn diag_zip_name(lang: Lang, date: &str) -> String {
        match lang {
            Lang::Ko => format!("{}-기록-{date}.zip", crate::APP_DIR),
            Lang::En => format!("{}-logs-{date}.zip", crate::APP_DIR),
        }
    }

    /// 설정 JSON에서 폴더 경로·파일 이름 패턴·예외 앱 목록 같은 개인정보 가능 항목을 가린다.
    pub(crate) fn sanitize_settings_for_diag(exported: &Value, include_shortcuts: bool) -> Value {
        let mut root = exported.clone();
        if let Some(settings) = root.get_mut("settings").and_then(Value::as_object_mut) {
            if !include_shortcuts {
                settings.remove("shortcuts");
            }
            if let Some(values) = settings.get_mut("values").and_then(Value::as_object_mut) {
                for key in ["output.folder", "output.template", "record.micDevice", "annotate.font"] {
                    if let Some(v) = values.get_mut(key) {
                        if v.as_str().is_some_and(|s| !s.is_empty()) {
                            *v = Value::String("<redacted>".into());
                        }
                    }
                }
                if let Some(excluded) = values.get_mut("capture.excluded") {
                    if let Some(arr) = excluded.as_array() {
                        let count = arr.len();
                        *excluded = Value::Array(Vec::new());
                        values.insert("capture.excludedCount".into(), json!(count));
                    }
                }
                if let Some(vault_excluded) = values.get_mut("clipboard.excludedApps") {
                    if let Some(arr) = vault_excluded.as_array() {
                        let count = arr.len();
                        *vault_excluded = Value::Array(Vec::new());
                        values.insert("clipboard.excludedAppsCount".into(), json!(count));
                    }
                }
            }
        }
        if let Some(obj) = root.as_object_mut() {
            obj.insert("shortcutsIncluded".into(), Value::Bool(include_shortcuts));
        }
        root
    }

    /// 따옴표 없는 경로에는 공백도 들어갈 수 있어 첫 홈 경로부터 줄 끝까지 가린다.
    /// 한 줄에 홈 경로가 여럿이면 각 경로의 OS 구분만 남긴다.
    fn redact_home_paths(line: &str) -> String {
        let normalized = line.to_ascii_lowercase().replace('\\', "/");
        let mut out = String::new();
        for (start, _) in normalized.match_indices('/') {
            let tail = &normalized[start..];
            let Some(root) = ["/users/", "/home/"].into_iter().find(|root| tail.starts_with(root)) else { continue };
            if out.is_empty() {
                out.push_str(&line[..start]);
            } else {
                out.push(' ');
            }
            let end = start + root.len();
            out.push_str(&line[start..end]);
            out.push_str("<user>");
            out.push(line.as_bytes()[end - 1] as char);
            out.push('…');
        }
        if out.is_empty() { line.to_owned() } else { out }
    }

    /// 로그에서 창 제목 관련 줄과 OS 경로 안의 사용자 이름을 가린다.
    pub(crate) fn sanitize_log_text(raw: &str) -> String {
        let mut lines = Vec::new();
        for line in raw.lines() {
            let lower = line.to_ascii_lowercase();
            if lower.contains("window_title") || lower.contains("windowtitle") || lower.contains("title=") {
                continue;
            }
            lines.push(redact_home_paths(line));
        }
        let mut out = lines.join("\n");
        if !out.is_empty() && raw.ends_with('\n') {
            out.push('\n');
        }
        out
    }

    pub(crate) fn build_diag_entries(input: &DiagInput<'_>) -> Vec<(String, Vec<u8>)> {
        let scales: Vec<f64> = input.layout.monitors.iter().map(|m| m.scale).collect();
        let resolutions: Vec<Value> = input
            .layout
            .monitors
            .iter()
            .map(|m| json!({ "w": m.bounds.w, "h": m.bounds.h, "scale": m.scale, "primary": m.primary }))
            .collect();
        let env_json = json!({
            "app": "ShookShok",
            "version": input.version,
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "channel": input.channel,
            "lang": input.lang.code(),
            "monitors": {
                "count": input.layout.monitors.len(),
                "scales": scales,
                "resolutions": resolutions,
            },
            "generatedDate": input.date,
        });
        let settings_json = sanitize_settings_for_diag(input.exported_settings, input.include_shortcuts);
        let mut entries = vec![
            ("environment.json".to_string(), serde_json::to_vec_pretty(&env_json).unwrap_or_default()),
            ("settings.json".to_string(), serde_json::to_vec_pretty(&settings_json).unwrap_or_default()),
        ];
        for (idx, raw) in input.logs.iter().enumerate() {
            let clean = sanitize_log_text(raw);
            entries.push((format!("logs/shookshok-{}.log", idx + 1), clean.into_bytes()));
        }
        entries
    }

    const fn make_crc32_table() -> [u32; 256] {
        let mut table = [0u32; 256];
        let mut i = 0usize;
        while i < 256 {
            let mut c = i as u32;
            let mut j = 0;
            while j < 8 {
                let mask = (c & 1).wrapping_neg();
                c = (c >> 1) ^ (0xEDB8_8320 & mask);
                j += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    }

    const CRC32_TABLE: [u32; 256] = make_crc32_table();

    pub(crate) fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc = (crc >> 8) ^ CRC32_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize];
        }
        !crc
    }

    /// 외부 의존성 없이 순수 Rust로 PKZIP(Stored, Method 0, UTF-8 이름)을 만든다.
    pub(crate) fn encode_zip_stored(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in entries {
            let name_bytes = name.as_bytes();
            let name_len = name_bytes.len().min(u16::MAX as usize) as u16;
            let data_len = data.len().min(u32::MAX as usize) as u32;
            let crc = crc32(&data[..data_len as usize]);
            let offset = out.len() as u32;

            // Local File Header (30 bytes + name)
            out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            out.extend_from_slice(&0u16.to_le_bytes()); // method = Stored
            out.extend_from_slice(&0u16.to_le_bytes()); // mod time
            out.extend_from_slice(&0u16.to_le_bytes()); // mod date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&data_len.to_le_bytes());
            out.extend_from_slice(&data_len.to_le_bytes());
            out.extend_from_slice(&name_len.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(&name_bytes[..name_len as usize]);
            out.extend_from_slice(&data[..data_len as usize]);

            // Central Directory Header (46 bytes + name)
            central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes()); // version made by
            central.extend_from_slice(&20u16.to_le_bytes()); // version needed
            central.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            central.extend_from_slice(&0u16.to_le_bytes()); // method = Stored
            central.extend_from_slice(&0u16.to_le_bytes()); // mod time
            central.extend_from_slice(&0u16.to_le_bytes()); // mod date
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&data_len.to_le_bytes());
            central.extend_from_slice(&data_len.to_le_bytes());
            central.extend_from_slice(&name_len.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra len
            central.extend_from_slice(&0u16.to_le_bytes()); // comment len
            central.extend_from_slice(&0u16.to_le_bytes()); // disk number start
            central.extend_from_slice(&0u16.to_le_bytes()); // internal file attrs
            central.extend_from_slice(&0u32.to_le_bytes()); // external file attrs
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(&name_bytes[..name_len as usize]);
        }

        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        let count = entries.len().min(u16::MAX as usize) as u16;
        out.extend_from_slice(&central);

        // End of Central Directory (22 bytes)
        out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk number
        out.extend_from_slice(&0u16.to_le_bytes()); // start disk
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out
    }

    pub(crate) fn build_diag_zip(input: &DiagInput<'_>) -> Vec<u8> {
        encode_zip_stored(&build_diag_entries(input))
    }

    fn read_log_tail(path: &Path) -> Option<String> {
        let mut f = std::fs::File::open(path).ok()?;
        let len = f.metadata().ok()?.len() as usize;
        let mut buf = Vec::new();
        if len > MAX_LOG_BYTES_PER_FILE {
            use std::io::{Seek, SeekFrom};
            f.seek(SeekFrom::End(-(MAX_LOG_BYTES_PER_FILE as i64))).ok()?;
            f.read_to_end(&mut buf).ok()?;
            let s = String::from_utf8_lossy(&buf);
            Some(s.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_else(|| s.into_owned()))
        } else {
            f.read_to_end(&mut buf).ok()?;
            Some(String::from_utf8_lossy(&buf).into_owned())
        }
    }

    /// 로그 폴더에서 최근 `.log` 파일 내용을 읽는다(원래 파일 이름은 쓰지 않는다).
    pub(crate) fn collect_log_texts(log_dir: &Path) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(log_dir) else { return Vec::new() };
        let mut files: Vec<(std::time::SystemTime, String, std::path::PathBuf)> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let p = e.path();
                if !p.is_file() || p.extension().and_then(|s| s.to_str()) != Some("log") {
                    return None;
                }
                let modified = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(std::time::UNIX_EPOCH);
                let name = p.file_name()?.to_string_lossy().into_owned();
                Some((modified, name, p))
            })
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        files.truncate(MAX_LOG_FILES);
        files.into_iter().filter_map(|(_, _, p)| read_log_tail(&p)).collect()
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagExportResult {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn write_unique_zip(dir: &std::path::Path, file_name: &str, bytes: &[u8]) -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stem = file_name.strip_suffix(".zip").unwrap_or(file_name);
    let unique = ink_domain::naming::unique_file_name(stem, "zip", |n| dir.join(n).exists());
    let path = dir.join(unique);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    std::io::Write::write_all(&mut f, bytes)?;
    Ok(path)
}

/// 설정 › 정보(일반) [기록 묶기](R2-DIAG-1): 앱 로그·환경·설정을 zip 하나로 다운로드 폴더에 저장한다. 통신 없음.
#[tauri::command]
pub async fn export_diagnostics<R: Runtime>(app: AppHandle<R>, include_shortcuts: Option<bool>) -> DiagExportResult {
    let include = include_shortcuts.unwrap_or(true);
    let (version, channel, lang, exported_settings, layout) = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        let st = s.state();
        (st.version, st.channel, s.lang(), s.export_file(), s.monitor_layout())
    };
    let log_dir = app.path().app_log_dir().ok();
    let download_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .or_else(|_| app.path().home_dir())
        .map_err(|e| e.to_string());
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let logs = log_dir.map(|d| diag::collect_log_texts(&d)).unwrap_or_default();
        let date = today();
        let bytes = diag::build_diag_zip(&diag::DiagInput {
            version: &version,
            channel,
            lang,
            layout: &layout,
            exported_settings: &exported_settings,
            include_shortcuts: include,
            logs: &logs,
            date: &date,
        });
        download_dir.and_then(|d| {
            let wanted = diag::diag_zip_name(lang, &date);
            write_unique_zip(&d, &wanted, &bytes).map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|e| format!("diag worker panicked: {e}"))
    .and_then(|r| r);
    match saved {
        Ok(path) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            *LAST_DIAG_ZIP.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
            let h = app.clone();
            let detail = name.clone();
            let _ = app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let s = ink.lock();
                let l = s.lang();
                let ev = IslandEvent::new(IslandKind::Result, tr_for(l, "island.diag.saved"))
                    .variant("result")
                    .detail(detail)
                    .button(&tr_for(l, "island.action.openFolder"), ACTION_DIAG_OPEN_FOLDER, None);
                s.island(ev);
            });
            telemetry::record_app(
                &app,
                ink_app::TelemetryEvent::activity("settings_action", Some("system_ui")).prop("action", "diag_zip"),
            );
            DiagExportResult { ok: true, name: Some(name), error: None }
        }
        Err(e) => {
            log::warn!("diag export failed: {e}");
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let s = ink.lock();
                s.island(IslandEvent::new(IslandKind::Problem, tr_for(s.lang(), "island.diag.failed")));
            });
            DiagExportResult { ok: false, name: None, error: Some(e) }
        }
    }
}

/// 화면(웹뷰)에서 난 오류를 앱 로그로(진단용 — 사용자 문제를 로그 하나로 볼 수 있게). 400자까지, 창 이름만 붙인다.
#[tauri::command]
pub fn ui_log<R: Runtime>(window: tauri::WebviewWindow<R>, level: String, message: String) {
    let msg: String = message.chars().take(400).collect();
    match level.as_str() {
        "error" => log::error!("ui {}: {msg}", window.label()),
        // 계측 요약(`perf:` 접두어) 같은 정보성 줄은 경고로 남기지 않는다
        "info" => log::info!("ui {}: {msg}", window.label()),
        _ => log::warn!("ui {}: {msg}", window.label()),
    }
}
