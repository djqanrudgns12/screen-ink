//! 출력 포맷·화질·고해상도 크기·녹화 화질/최대 해상도 순수 계약.

use serde::{Deserialize, Serialize};

/// 정지 이미지 파일 저장 포맷(클립보드 무손실과 분리).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    #[default]
    Png,
    Jpg,
    Webp,
}

impl ImageFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
        }
    }

    pub fn ext(self) -> &'static str {
        self.as_str()
    }

    pub fn from_str_lossy(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpg),
            "webp" => Some(Self::Webp),
            _ => None,
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        Self::from_str_lossy(ext.trim_start_matches('.'))
    }

    pub fn supports_alpha(self) -> bool {
        matches!(self, Self::Png | Self::Webp)
    }

    pub fn max_dimension(self) -> Option<u32> {
        match self {
            Self::Png => None,
            Self::Jpg => Some(65_535),
            Self::Webp => Some(16_383),
        }
    }
}

/// 초보자 친화 3단계 저장 화질 프리셋.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageQuality {
    Sharp,
    #[default]
    Balanced,
    Compact,
}

impl ImageQuality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sharp => "sharp",
            Self::Balanced => "balanced",
            Self::Compact => "compact",
        }
    }

    pub fn from_str_lossy(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sharp" => Some(Self::Sharp),
            "balanced" => Some(Self::Balanced),
            "compact" => Some(Self::Compact),
            _ => None,
        }
    }

    /// JPEG 인코딩 `(quality, use_4_4_4)`: Sharp=92(4:4:4), Balanced=85(4:4:4), Compact=75(4:2:0).
    pub fn jpeg_params(self) -> (u8, bool) {
        match self {
            Self::Sharp => (92, true),
            Self::Balanced => (85, true),
            Self::Compact => (75, false),
        }
    }

    /// WebP 손실 인코딩 품질(0..=100): Sharp=90, Balanced=82, Compact=70.
    pub fn webp_quality(self) -> f32 {
        match self {
            Self::Sharp => 90.0,
            Self::Balanced => 82.0,
            Self::Compact => 70.0,
        }
    }
}

/// 고해상도(HiDPI / Retina) 저장 크기 모드.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScaleMode {
    #[default]
    Native,
    #[serde(rename = "logical1x")]
    Logical1x,
    Half,
    #[serde(rename = "max1920")]
    Max1920,
}

impl ScaleMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Logical1x => "logical1x",
            Self::Half => "half",
            Self::Max1920 => "max1920",
        }
    }

    pub fn from_str_lossy(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "native" => Some(Self::Native),
            "logical1x" => Some(Self::Logical1x),
            "half" => Some(Self::Half),
            "max1920" => Some(Self::Max1920),
            _ => None,
        }
    }
}

/// 정지 이미지 저장 설정을 어느 묶음에서 읽을지(설정 › 화면 캡처의 「이미지 파일 저장 시」).
///
/// 캡처 종류별 묶음이 `직접 설정`이 아니거나 항목이 빈 값이면 「파일·저장」 탭 값(`output.*`)을 따른다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputProfile {
    /// 「파일·저장」 탭 값만 쓴다(핀·판서·칠판 저장).
    #[default]
    Default,
    /// 영역 캡처(F1)와 지연·스크롤·고정 영역 등 빠른 캡처가 아닌 캡처.
    Capture,
    /// 빠른 캡처(화면 전체·활성 창·창 고르기).
    Quick,
}

impl OutputProfile {
    /// 캡처 결과의 묶음: 빠른 캡처 정책으로 찍은 결과만 `Quick`.
    pub fn for_capture(quick: bool) -> Self {
        if quick { Self::Quick } else { Self::Capture }
    }

    /// `[직접 설정 스위치, 형식, 화질, 해상도]` 설정 키. 기본 묶음은 `None`.
    pub fn keys(self) -> Option<[&'static str; 4]> {
        match self {
            Self::Default => None,
            Self::Capture => Some(["capture.outputCustom", "capture.format", "capture.quality", "capture.scaleMode"]),
            Self::Quick => Some(["capture.quickOutputCustom", "capture.quickFormat", "capture.quickQuality", "capture.quickScaleMode"]),
        }
    }
}

/// 한 묶음에서 실제로 쓸 형식·화질·해상도.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutputChoice {
    pub format: ImageFormat,
    pub quality: ImageQuality,
    pub scale_mode: ScaleMode,
}

impl OutputChoice {
    /// 설정 값을 읽어 묶음의 형식·화질·해상도를 정한다(`str_of`·`bool_of` = 설정 읽기).
    pub fn resolve<'a>(profile: OutputProfile, str_of: impl Fn(&str) -> &'a str, bool_of: impl Fn(&str) -> bool) -> Self {
        let base = Self {
            format: ImageFormat::from_str_lossy(str_of("output.format")).unwrap_or_default(),
            quality: ImageQuality::from_str_lossy(str_of("output.quality")).unwrap_or_default(),
            scale_mode: ScaleMode::from_str_lossy(str_of("output.scaleMode")).unwrap_or_default(),
        };
        let Some([custom, format, quality, scale_mode]) = profile.keys() else { return base };
        if !bool_of(custom) {
            return base;
        }
        Self {
            format: ImageFormat::from_str_lossy(str_of(format)).unwrap_or(base.format),
            quality: ImageQuality::from_str_lossy(str_of(quality)).unwrap_or(base.quality),
            scale_mode: ScaleMode::from_str_lossy(str_of(scale_mode)).unwrap_or(base.scale_mode),
        }
    }
}

/// 일회성(토스트/툴바) 저장 옵션 오버라이드.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveImageOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<ImageFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<ImageQuality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_mode: Option<ScaleMode>,
}

/// 정지 이미지 저장 시 필요한 모든 옵션 및 원본 메타데이터 스냅숏.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveImageOpts {
    pub format: ImageFormat,
    pub quality: ImageQuality,
    pub scale_mode: ScaleMode,
    pub date_subfolder: bool,
    pub source_scale: f64,
    pub scale_known: bool,
    pub spans_mixed_dpi: bool,
    pub has_alpha: bool,
}

impl Default for SaveImageOpts {
    fn default() -> Self {
        Self {
            format: ImageFormat::Png,
            quality: ImageQuality::Balanced,
            scale_mode: ScaleMode::Native,
            date_subfolder: false,
            source_scale: 1.0,
            scale_known: false,
            spans_mixed_dpi: false,
            has_alpha: false,
        }
    }
}

impl SaveImageOpts {
    /// 실제 `logical1x` 다운스케일이 가능·안전한지 판정한다(단일 배율, known, > 1.01).
    pub fn should_downscale(&self) -> bool {
        self.scale_mode == ScaleMode::Logical1x
            && self.scale_known
            && !self.spans_mixed_dpi
            && self.source_scale.is_finite()
            && self.source_scale > 1.01
    }

    /// 최종 출력 크기 `(w, h)`를 반환한다.
    pub fn target_size(&self, w: u32, h: u32) -> (u32, u32) {
        if w == 0 || h == 0 {
            return (w, h);
        }
        let factor = match self.scale_mode {
            ScaleMode::Logical1x if self.should_downscale() => 1.0 / self.source_scale,
            ScaleMode::Half => 0.5,
            // 일반 화면은 긴 변 1920px, 긴 띠는 짧은 변 1920px. 4:1~6:1 사이는 연속 보간한다.
            ScaleMode::Max1920 => {
                let (short, long) = (f64::from(w.min(h)), f64::from(w.max(h)));
                let blend = (long / short - 4.0).clamp(0.0, 2.0) / 2.0;
                (1.0 - blend) * (1920.0 / long).min(1.0) + blend * (1920.0 / short).min(1.0)
            }
            _ => 1.0,
        };
        let size = |side: u32| (f64::from(side) * factor).round().clamp(1.0, f64::from(side)) as u32;
        (size(w), size(h))
    }

    pub fn with_override(&self, ov: &SaveImageOverride) -> Self {
        let mut out = self.clone();
        if let Some(f) = ov.format {
            out.format = f;
        }
        if let Some(q) = ov.quality {
            out.quality = q;
        }
        if let Some(s) = ov.scale_mode {
            out.scale_mode = s;
        }
        out
    }

    pub fn opts_key(&self) -> String {
        format!(
            "{}:{}:{}:{}:{:.3}:{}:{}",
            self.format.as_str(),
            self.quality.as_str(),
            self.scale_mode.as_str(),
            self.date_subfolder as u8,
            self.source_scale,
            self.scale_known as u8,
            self.spans_mixed_dpi as u8,
        )
    }
}

/// 지정 폴더 설정값 비교용: 앞뒤 공백·끝 구분자를 떼어 같은 폴더를 같은 값으로 본다.
fn folder_key(s: &str) -> &str {
    let t = s.trim();
    let stripped = t.trim_end_matches(['/', '\\']);
    if stripped.is_empty() { t } else { stripped }
}

/// 다른 이름으로 저장 대화상자의 시작 폴더 후보(앞이 우선, 중복 없음).
///
/// - `remembered`·`remembered_base`: 직전 다른 이름으로 저장에 실제로 쓴 폴더와 그때의 지정 폴더 설정값.
///   지정 폴더 설정이 그 뒤 바뀌었으면(`remembered_base` ≠ `designated_setting`) 기억은 쓰지 않는다.
/// - `designated_setting`: 지금 지정 폴더 설정값(빈 값 = 어댑터 기본 폴더).
/// - `designated_folder`: 실제 지정 폴더 경로(빈 설정이면 어댑터 기본 폴더로 채운 값).
/// - `date_dir`: 날짜 하위 폴더를 쓰면 그 이름 — 지정 폴더 아래 날짜 폴더를 지정 폴더보다 앞에 둔다.
///
/// 존재 여부는 여기서 보지 않는다(어댑터가 백그라운드에서 앞에서부터 확인).
pub fn save_as_dir_candidates(
    remembered: &str,
    remembered_base: &str,
    designated_setting: &str,
    designated_folder: &str,
    date_dir: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |p: String| {
        if !p.trim().is_empty() && !out.iter().any(|o| folder_key(o) == folder_key(&p)) {
            out.push(p);
        }
    };
    let remembered = remembered.trim();
    if !remembered.is_empty() && folder_key(remembered_base) == folder_key(designated_setting) {
        push(remembered.to_string());
    }
    let designated = designated_folder.trim();
    if !designated.is_empty() {
        if let Some(date) = date_dir.map(str::trim).filter(|d| !d.is_empty()) {
            push(std::path::Path::new(designated).join(date).to_string_lossy().into_owned());
        }
        push(designated.to_string());
    }
    out
}

/// F3 화면 녹화 화질 3단계.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordQuality {
    High,
    #[default]
    Standard,
    Compact,
}

impl RecordQuality {
    pub fn from_str_lossy(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "high" => Some(Self::High),
            "standard" => Some(Self::Standard),
            "compact" => Some(Self::Compact),
            _ => None,
        }
    }

    pub fn bpp_factor(self) -> f64 {
        match self {
            Self::High => 0.12,
            Self::Standard => 0.08,
            Self::Compact => 0.05,
        }
    }
}

/// F3 최대 녹화 해상도 상한.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordMaxResolution {
    #[default]
    #[serde(rename = "original")]
    Original,
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "720p")]
    P720,
}

impl RecordMaxResolution {
    pub fn from_str_lossy(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "original" => Some(Self::Original),
            "1080p" => Some(Self::P1080),
            "720p" => Some(Self::P720),
            _ => None,
        }
    }

    /// 가로 기준 경계 상자 `(max_w, max_h)`.
    pub fn bounds(self) -> Option<(u32, u32)> {
        match self {
            Self::Original => None,
            Self::P1080 => Some((1920, 1080)),
            Self::P720 => Some((1280, 720)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_choice_follows_default_unless_profile_is_custom() {
        let values = std::collections::HashMap::from([
            ("output.format", "webp"),
            ("output.quality", "sharp"),
            ("output.scaleMode", "half"),
            ("capture.format", "jpg"),
            ("capture.quality", "compact"),
            ("capture.scaleMode", "max1920"),
            ("capture.quickFormat", ""),
            ("capture.quickQuality", "balanced"),
            ("capture.quickScaleMode", ""),
        ]);
        let custom = std::cell::Cell::new(false);
        let str_of = |k: &str| values.get(k).copied().unwrap_or("");
        let bool_of = |k: &str| custom.get() && (k == "capture.outputCustom" || k == "capture.quickOutputCustom");
        let base = OutputChoice { format: ImageFormat::Webp, quality: ImageQuality::Sharp, scale_mode: ScaleMode::Half };

        assert_eq!(OutputChoice::resolve(OutputProfile::Default, str_of, bool_of), base);
        assert_eq!(OutputChoice::resolve(OutputProfile::Capture, str_of, bool_of), base, "직접 설정이 꺼져 있으면 기본값");
        assert_eq!(OutputChoice::resolve(OutputProfile::Quick, str_of, bool_of), base);

        custom.set(true);
        assert_eq!(OutputChoice::resolve(OutputProfile::Default, str_of, bool_of), base, "기본 묶음은 직접 설정과 무관");
        assert_eq!(
            OutputChoice::resolve(OutputProfile::Capture, str_of, bool_of),
            OutputChoice { format: ImageFormat::Jpg, quality: ImageQuality::Compact, scale_mode: ScaleMode::Max1920 }
        );
        assert_eq!(
            OutputChoice::resolve(OutputProfile::Quick, str_of, bool_of),
            OutputChoice { format: ImageFormat::Webp, quality: ImageQuality::Balanced, scale_mode: ScaleMode::Half },
            "빈 항목은 기본값을 따른다"
        );
    }

    #[test]
    fn output_profile_for_capture_and_keys() {
        assert_eq!(OutputProfile::for_capture(true), OutputProfile::Quick);
        assert_eq!(OutputProfile::for_capture(false), OutputProfile::Capture);
        assert_eq!(OutputProfile::default(), OutputProfile::Default);
        assert!(OutputProfile::Default.keys().is_none());
        assert_eq!(OutputProfile::Quick.keys().unwrap()[0], "capture.quickOutputCustom");
    }

    fn joined(base: &str, sub: &str) -> String {
        std::path::Path::new(base).join(sub).to_string_lossy().into_owned()
    }

    #[test]
    fn 다른이름저장_시작폴더는_기억한_폴더가_지정폴더보다_앞선다() {
        let c = save_as_dir_candidates("/home/u/Desktop/모음", "", "", "/home/u/Pictures/Shookshok", None);
        assert_eq!(c, vec!["/home/u/Desktop/모음".to_string(), "/home/u/Pictures/Shookshok".to_string()]);
    }

    #[test]
    fn 지정폴더_설정이_바뀌면_기억한_폴더는_버린다() {
        let c = save_as_dir_candidates("/old/picked", "/old/base", "/new/base", "/new/base", None);
        assert_eq!(c, vec!["/new/base".to_string()]);
        // 끝 구분자·공백만 다른 값은 같은 지정 폴더로 본다
        let same = save_as_dir_candidates("/picked", "D:\\Cap\\", " D:\\Cap", "D:\\Cap", None);
        assert_eq!(same.first().map(String::as_str), Some("/picked"));
    }

    #[test]
    fn 날짜_하위폴더를_쓰면_지정폴더_아래_날짜폴더가_먼저다() {
        let c = save_as_dir_candidates("", "", "", "/p/Shookshok", Some("2026-12-06"));
        assert_eq!(c, vec![joined("/p/Shookshok", "2026-12-06"), "/p/Shookshok".to_string()]);
    }

    #[test]
    fn 기억과_지정폴더가_같으면_한번만_넣고_빈_값은_뺀다() {
        let c = save_as_dir_candidates("/p/Shookshok/", "", "", "/p/Shookshok", None);
        assert_eq!(c, vec!["/p/Shookshok/".to_string()]);
        assert!(save_as_dir_candidates("  ", "", "", " ", Some("2026-12-06")).is_empty());
    }

    #[test]
    fn 절반과_긴변_1920_해상도는_비율을_지키고_긴_띠는_뭉개지_않는다() {
        let opts = |scale_mode| SaveImageOpts { scale_mode, ..SaveImageOpts::default() };
        assert_eq!(opts(ScaleMode::Half).target_size(1, 1), (1, 1), "1 px 아래로 줄지 않는다");
        assert_eq!(opts(ScaleMode::Half).target_size(3, 5), (2, 3));
        assert_eq!(opts(ScaleMode::Max1920).target_size(1280, 720), (1280, 720), "이미 작으면 그대로");
        assert_eq!(opts(ScaleMode::Max1920).target_size(3840, 2160), (1920, 1080));
        assert_eq!(opts(ScaleMode::Max1920).target_size(2160, 3840), (1080, 1920));
        let narrow = opts(ScaleMode::Max1920);
        let before = narrow.target_size(1000, 4000);
        let after = narrow.target_size(1000, 4001);
        assert!(after.0.abs_diff(before.0) <= 1 && after.1.abs_diff(before.1) <= 2);
        // 스크롤 캡처 같은 4:1 넘는 긴 띠: 짧은 변 기준
        assert_eq!(opts(ScaleMode::Max1920).target_size(1200, 12000), (1200, 12000));
        assert_eq!(opts(ScaleMode::Max1920).target_size(2560, 16000), (1920, 12000));
    }

    #[test]
    fn 포맷_화질_배율_계약과_오버라이드() {
        assert_eq!(ImageFormat::from_extension(".JPEG"), Some(ImageFormat::Jpg));
        assert_eq!(ImageFormat::from_extension("webp"), Some(ImageFormat::Webp));
        assert_eq!(ImageFormat::Jpg.max_dimension(), Some(65_535));
        assert_eq!(ImageFormat::Webp.max_dimension(), Some(16_383));
        assert_eq!(ImageQuality::Sharp.jpeg_params(), (92, true));
        assert_eq!(ImageQuality::Balanced.jpeg_params(), (85, true));
        assert_eq!(ImageQuality::Compact.jpeg_params(), (75, false));

        let mut base = SaveImageOpts {
            format: ImageFormat::Png,
            quality: ImageQuality::Balanced,
            scale_mode: ScaleMode::Logical1x,
            source_scale: 2.0,
            scale_known: true,
            ..Default::default()
        };
        assert_eq!(base.target_size(3840, 2160), (1920, 1080));

        // 혼합 DPI 또는 출처 미상은 1x 축소를 적용하지 않는다.
        base.spans_mixed_dpi = true;
        assert!(!base.should_downscale());
        assert_eq!(base.target_size(3840, 2160), (3840, 2160));
        base.spans_mixed_dpi = false;
        base.scale_known = false;
        assert_eq!(base.target_size(3840, 2160), (3840, 2160));

        base.scale_known = true;
        let ov = base.with_override(&SaveImageOverride {
            format: Some(ImageFormat::Jpg),
            quality: Some(ImageQuality::Compact),
            scale_mode: Some(ScaleMode::Native),
        });
        assert_eq!(ov.format, ImageFormat::Jpg);
        assert_eq!(ov.quality, ImageQuality::Compact);
        assert_eq!(ov.target_size(3840, 2160), (3840, 2160));
    }
}
