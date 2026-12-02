//! 파일 이름 규칙(R-OUT-1) — `{yyyy}{MM}{dd}{HH}{mm}{ss}{앱}{n}` 토큰만, 금지 글자 경고,
//! 같은 이름이면 ` (2)`, 경로가 260자를 넘으면 이름 앞부분을 줄인다(05 §11-5·6).

use crate::i18n::{tr, trf, Lang};
use serde::{Deserialize, Serialize};

pub const TOKENS: [&str; 8] = ["yyyy", "MM", "dd", "HH", "mm", "ss", "앱", "n"];
/// 템플릿 결과(확장자 빼고) 최대 글자 수(05 §1).
pub const MAX_STEM_CHARS: usize = 200;
/// Windows 기본 경로 한도.
pub const MAX_PATH_CHARS: usize = 260;
/// 파일명 단일 컴포넌트 UTF-8 바이트 상한(macOS APFS/POSIX `NAME_MAX` 255바이트 여유 확보).
pub const MAX_FILE_NAME_BYTES: usize = 240;
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NamingError {
    Empty,
    UnknownToken(String),
    Unclosed,
    ForbiddenChar(char),
    TooLong,
}

impl NamingError {
    pub fn message(&self, lang: Lang) -> String {
        match self {
            Self::Empty => tr(lang, "naming.error.empty"),
            Self::UnknownToken(tok) => trf(lang, "naming.error.unknownToken", &[("token", tok)]),
            Self::Unclosed => tr(lang, "naming.error.unclosed"),
            Self::ForbiddenChar(ch) => trf(lang, "naming.error.forbiddenChar", &[("ch", ch)]),
            Self::TooLong => tr(lang, "naming.error.tooLong"),
        }
    }
}

impl std::fmt::Display for NamingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message(Lang::Ko))
    }
}

impl std::error::Error for NamingError {}

/// 렌더에 쓰는 값. `app`은 실행 파일 이름 줄기(예: "chrome")만 — 창 제목은 쓰지 않는다.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameContext {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub app: Option<String>,
    /// 오늘의 순번(1부터)
    pub n: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Lit(String),
    Tok(&'static str),
}

fn parse(template: &str) -> Result<Vec<Part>, NamingError> {
    let mut parts = Vec::new();
    let mut lit = String::new();
    let mut chars = template.chars();
    while let Some(c) = chars.next() {
        if c != '{' {
            if FORBIDDEN.contains(&c) || c.is_control() {
                return Err(NamingError::ForbiddenChar(c));
            }
            lit.push(c);
            continue;
        }
        let mut name = String::new();
        let mut closed = false;
        for c in chars.by_ref() {
            if c == '}' {
                closed = true;
                break;
            }
            name.push(c);
        }
        if !closed {
            return Err(NamingError::Unclosed);
        }
        let tok = TOKENS.iter().find(|t| **t == name || (name.eq_ignore_ascii_case("app") && **t == "앱")).ok_or(NamingError::UnknownToken(name))?;
        if !lit.is_empty() {
            parts.push(Part::Lit(std::mem::take(&mut lit)));
        }
        parts.push(Part::Tok(tok));
    }
    if !lit.is_empty() {
        parts.push(Part::Lit(lit));
    }
    if parts.is_empty() {
        return Err(NamingError::Empty);
    }
    Ok(parts)
}

/// 설정에 넣기 전 검사.
pub fn validate(template: &str) -> Result<(), NamingError> {
    let parts = parse(template.trim())?;
    let sample = render_parts(&parts, &NameContext { year: 2026, month: 12, day: 31, hour: 23, minute: 59, second: 59, app: None, n: 999 });
    if sample.chars().count() > MAX_STEM_CHARS {
        return Err(NamingError::TooLong);
    }
    Ok(())
}

fn render_parts(parts: &[Part], ctx: &NameContext) -> String {
    let mut out = String::new();
    for p in parts {
        match p {
            Part::Lit(s) => out.push_str(s),
            Part::Tok("yyyy") => out.push_str(&format!("{:04}", ctx.year)),
            Part::Tok("MM") => out.push_str(&format!("{:02}", ctx.month)),
            Part::Tok("dd") => out.push_str(&format!("{:02}", ctx.day)),
            Part::Tok("HH") => out.push_str(&format!("{:02}", ctx.hour)),
            Part::Tok("mm") => out.push_str(&format!("{:02}", ctx.minute)),
            Part::Tok("ss") => out.push_str(&format!("{:02}", ctx.second)),
            Part::Tok("앱") => out.push_str(&sanitize(ctx.app.as_deref().unwrap_or("screen"))),
            Part::Tok("n") => out.push_str(&ctx.n.max(1).to_string()),
            Part::Tok(_) => {}
        }
    }
    out
}

/// 템플릿 → 파일 이름 줄기(확장자 없음). 결과도 한 번 더 정리한다(앱 이름 등 바깥 값).
pub fn render(template: &str, ctx: &NameContext) -> Result<String, NamingError> {
    let parts = parse(template.trim())?;
    let s = sanitize(&render_parts(&parts, ctx));
    Ok(if s.is_empty() { "Shookshok".into() } else { s })
}

/// 금지 글자·제어 문자를 `_`로, 끝의 점·공백 제거, 예약 이름(CON·NUL·COM1…)은 앞에 `_`.
pub fn sanitize(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if FORBIDDEN.contains(&c) || c.is_control() { '_' } else { c }).collect();
    while out.ends_with('.') || out.ends_with(' ') {
        out.pop();
    }
    let upper = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((upper.starts_with("COM") || upper.starts_with("LPT")) && upper.len() == 4 && upper[3..].chars().all(|c| ('1'..='9').contains(&c)));
    if reserved {
        out.insert(0, '_');
    }
    out
}

/// 날짜별 하위 폴더 이름(`YYYY-MM-DD`).
pub fn date_folder_name(ctx: &NameContext) -> String {
    format!("{:04}-{:02}-{:02}", ctx.year, ctx.month, ctx.day)
}

/// 폴더 경로 길이 + 구분자 + `" (9999)."` + 확장자 + 종료 NUL까지 **UTF-16 코드 유닛** 기준으로
/// `MAX_PATH_CHARS`(260) 안에, 동시에 단일 파일명 **UTF-8 바이트** 길이를 `MAX_FILE_NAME_BYTES`(240) 안에 맞도록
/// 줄기 **앞부분**을 줄이고 절단 후 예약어(`CON`·`NUL` 등)를 다시 정화한다. 공간이 0이면 `None` 반환(`B-14`, `C2-27`).
pub fn fit_path_checked(dir: &str, stem: &str, ext: &str) -> Option<String> {
    let dir_u16 = dir.encode_utf16().count();
    let ext_u16 = ext.encode_utf16().count();
    // dir + '\' + stem + " (9999)"(7) + '.'(1) + ext + NUL(1)
    let overhead_u16 = dir_u16 + 1 + 7 + 1 + ext_u16 + 1;
    let budget_u16 = MAX_PATH_CHARS.saturating_sub(overhead_u16);
    // stem + " (9999)."(8) + ext
    let overhead_u8 = 7 + 1 + ext.len();
    let budget_u8 = MAX_FILE_NAME_BYTES.saturating_sub(overhead_u8);
    if budget_u16 == 0 || budget_u8 == 0 {
        return None;
    }
    let fits = |s: &str| !s.is_empty() && s.encode_utf16().count() <= budget_u16 && s.len() <= budget_u8;
    if fits(stem) {
        let clean = sanitize(stem);
        if fits(&clean) {
            return Some(clean);
        }
    }
    // 뒤쪽 날짜·순번을 살리며 UTF-16 단위·UTF-8 바이트가 모두 예산 이하가 되는 접미사를 구한다.
    let chars: Vec<char> = stem.chars().collect();
    let mut acc_u16 = 0usize;
    let mut acc_u8 = 0usize;
    let mut keep_start = chars.len();
    for (idx, ch) in chars.iter().enumerate().rev() {
        let u16_len = ch.len_utf16();
        let u8_len = ch.len_utf8();
        if acc_u16 + u16_len > budget_u16 || acc_u8 + u8_len > budget_u8 {
            break;
        }
        acc_u16 += u16_len;
        acc_u8 += u8_len;
        keep_start = idx;
    }
    while keep_start < chars.len() {
        let raw: String = chars[keep_start..].iter().collect();
        let out = sanitize(&raw);
        if fits(&out) {
            return Some(out);
        }
        keep_start += 1;
    }
    None
}

/// 폴더 경로 길이까지 합쳐 260자를 넘으면 줄기 **앞부분**을 줄인다(뒤쪽 날짜·순번을 살림).
pub fn fit_path(dir: &str, stem: &str, ext: &str) -> String {
    fit_path_checked(dir, stem, ext).unwrap_or_default()
}

/// 같은 이름이 있으면 ` (2)`, ` (3)` … 를 붙인다. `exists`는 "확장자 포함 파일 이름"을 받는다.
pub fn unique_file_name(stem: &str, ext: &str, exists: impl Fn(&str) -> bool) -> String {
    let first = format!("{stem}.{ext}");
    if !exists(&first) {
        return first;
    }
    (2..10_000).map(|i| format!("{stem} ({i}).{ext}")).find(|n| !exists(n)).unwrap_or_else(|| format!("{stem} (x).{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> NameContext {
        NameContext { year: 2026, month: 3, day: 4, hour: 9, minute: 5, second: 7, app: Some("chrome".into()), n: 3 }
    }

    #[test]
    fn 토큰_치환() {
        assert_eq!(render("수업_{yyyy}{MM}{dd}_{n}", &ctx()).unwrap(), "수업_20260304_3");
        assert_eq!(render("{HH}{mm}{ss}-{앱}", &ctx()).unwrap(), "090507-chrome");
        assert_eq!(render("{app}", &ctx()).unwrap(), "chrome");
    }

    #[test]
    fn 금지_글자와_모르는_칸() {
        assert_eq!(validate("a/b"), Err(NamingError::ForbiddenChar('/')));
        assert_eq!(validate("{yyyy"), Err(NamingError::Unclosed));
        assert_eq!(validate("{year}"), Err(NamingError::UnknownToken("year".into())));
        assert_eq!(validate("   "), Err(NamingError::Empty));
        assert_eq!(validate(&"가".repeat(201)), Err(NamingError::TooLong));
        assert!(validate("Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}").is_ok());
    }

    #[test]
    fn 바깥_값도_정리하고_예약_이름을_피한다() {
        let mut c = ctx();
        c.app = Some("a:b?".into());
        assert_eq!(render("{앱}", &c).unwrap(), "a_b_");
        assert_eq!(sanitize("CON"), "_CON");
        assert_eq!(sanitize("com1.txt"), "_com1.txt");
        assert_eq!(sanitize("이름. "), "이름");
    }

    #[test]
    fn 중복이면_2를_붙인다() {
        let taken = ["a.png", "a (2).png"];
        assert_eq!(unique_file_name("a", "png", |n| taken.contains(&n)), "a (3).png");
        assert_eq!(unique_file_name("b", "png", |n| taken.contains(&n)), "b.png");
    }

    #[test]
    fn 긴_경로는_앞부분을_줄인다() {
        let dir = format!("C:\\{}", "d".repeat(200));
        let stem = format!("{}_20260304_3", "x".repeat(100));
        let fitted = fit_path(&dir, &stem, "png");
        assert!(fitted.ends_with("_20260304_3"));
        assert!(dir.encode_utf16().count() + 1 + fitted.encode_utf16().count() + 7 + 1 + 3 < MAX_PATH_CHARS);

        // B-14: 이모지(UTF-16 2단위) + " (9999).webp" + NUL 예산 검사 & 너무 긴 폴더 시 None
        let emoji_stem = format!("{}_20260304", "🎨".repeat(30));
        let fitted_emoji = fit_path_checked(&dir, &emoji_stem, "webp").unwrap();
        let total_u16 = dir.encode_utf16().count() + 1 + fitted_emoji.encode_utf16().count() + 7 + 1 + 4 + 1;
        assert!(total_u16 <= MAX_PATH_CHARS);

        let too_long_dir = format!("C:\\{}", "d".repeat(250));
        assert_eq!(fit_path_checked(&too_long_dir, "abc", "webp"), None);
        assert_eq!(date_folder_name(&ctx()), "2026-03-04");
    }

    #[test]
    fn 절단_후_예약어_노출과_utf8_바이트_상한을_방어한다() {
        // 긴 폴더에서 앞부분이 잘려 뒤쪽 "CON"만 남는 경우에도 예약어가 노출되지 않아야 한다.
        let dir = format!("C:\\{}", "d".repeat(242)); // overhead = 242 + 1 + 7 + 1 + 3 + 1 = 255 -> budget 5
        let stem = format!("{}_CON", "x".repeat(200));
        if let Some(fitted) = fit_path_checked(&dir, &stem, "png") {
            assert_ne!(fitted.to_ascii_uppercase(), "CON");
            assert!(fitted.encode_utf16().count() <= 5);
        }

        // 짧은 폴더에서도 한글 100자(300바이트)는 macOS NAME_MAX(255B) 이내로 잘려야 한다.
        let ko_stem = "가".repeat(100);
        let fitted_ko = fit_path_checked("/tmp", &ko_stem, "png").unwrap();
        let full_name = format!("{fitted_ko} (9999).png");
        assert!(
            full_name.len() <= 240,
            "파일명 바이트 길이가 너무 김: {}",
            full_name.len()
        );
    }

    #[test]
    fn 다국어_오류_문구() {
        assert_eq!(NamingError::Empty.message(Lang::Ko), "이름 규칙이 비어 있어요");
        assert_eq!(NamingError::Empty.message(Lang::En), "File name pattern is empty");
        assert_eq!(NamingError::UnknownToken("year".into()).message(Lang::Ko), "지원하지 않는 항목이에요: {year}");
        assert_eq!(NamingError::UnknownToken("year".into()).message(Lang::En), "Unsupported token: {year}");
        assert_eq!(NamingError::Unclosed.message(Lang::En), "Missing closing '}'");
        assert_eq!(NamingError::ForbiddenChar('/').message(Lang::En), "Character not allowed in file name: /");
        assert_eq!(NamingError::TooLong.message(Lang::En), "File name is too long (max 200 chars)");
    }
}
