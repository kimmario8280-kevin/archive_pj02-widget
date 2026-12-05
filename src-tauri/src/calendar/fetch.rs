//! ICS 주소 검사와 다운로드. 주소는 비밀값(NFR-3): 오류·로그에 원문을 넣지 않고 종류 코드로만 바꾼다.

use std::time::Duration;

/// 갱신 실패 종류. 밖(state.json·이벤트·화면)으로는 `code()` 문자열만 나간다.
#[derive(Debug, Clone, PartialEq)]
pub enum FailKind {
    NoUrl,
    Network,
    Timeout,
    Http(u16),
    TooLarge,
    NotIcs,
    Keyring,
    Io,
}

impl FailKind {
    pub fn code(&self) -> String {
        match self {
            FailKind::NoUrl => "noUrl".into(),
            FailKind::Network => "network".into(),
            FailKind::Timeout => "timeout".into(),
            FailKind::Http(n) => format!("http:{n}"),
            FailKind::TooLarge => "tooLarge".into(),
            FailKind::NotIcs => "notIcs".into(),
            FailKind::Keyring => "keyring".into(),
            FailKind::Io => "io".into(),
        }
    }
}

pub const URL_RULE: &str = "구글 캘린더 iCal 비공개 주소(https://calendar.google.com/….ics)만 넣을 수 있어요";
pub const TIMEOUT: Duration = Duration::from_secs(20);
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_REDIRECTS: u32 = 3;

/// `https://calendar.google.com/…​.ics`만 받는다. 거절 문구는 고정(입력을 되풀이하지 않음).
pub fn validate_ics_url(url: &str) -> Result<(), String> {
    let ok = (|| {
        if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return None;
        }
        let rest = url.strip_prefix("https://")?;
        let (host, path) = rest.split_once('/')?;
        // 사용자 정보(`a@`)·포트·다른 호스트는 거절 — 대소문자만 무시
        if !host.eq_ignore_ascii_case("calendar.google.com") {
            return None;
        }
        let path = path.split(['?', '#']).next().unwrap_or("");
        path.to_ascii_lowercase().ends_with(".ics").then_some(())
    })();
    ok.ok_or_else(|| URL_RULE.to_string())
}

/// ICS 본문을 받는다: 전체 20초, 본문 10MB, 리다이렉트 3회, https만.
/// ureq 오류(문구에 주소가 들어 있음)는 `FailKind`로만 바꾸고 원문은 버린다.
pub fn download(url: &str) -> Result<String, FailKind> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .max_redirects(MAX_REDIRECTS)
        .https_only(true)
        .build()
        .into();
    let mut resp = agent.get(url).call().map_err(kind_of)?;
    resp.body_mut().with_config().limit(MAX_BYTES).read_to_string().map_err(kind_of)
}

/// ureq 오류 → 종류. 원래 오류(주소 포함 가능)는 여기서 버린다.
fn kind_of(e: ureq::Error) -> FailKind {
    match e {
        ureq::Error::StatusCode(n) => FailKind::Http(n),
        ureq::Error::Timeout(_) => FailKind::Timeout,
        ureq::Error::BodyExceedsLimit(_) => FailKind::TooLarge,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::TimedOut => FailKind::Timeout,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::InvalidData => FailKind::NotIcs, // UTF-8 아님
        _ => FailKind::Network,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE: &str = "https://calendar.google.com/calendar/ical/fake%40example.com/private-0000/basic.ics";

    #[test]
    fn validate_accepts_google_ics() {
        assert_eq!(validate_ics_url(FAKE), Ok(()));
        assert_eq!(validate_ics_url(&format!("  {FAKE}  ").trim().to_string()), Ok(()));
    }

    #[test]
    fn validate_rejects_http() {
        assert!(validate_ics_url(&FAKE.replacen("https", "http", 1)).is_err());
    }

    #[test]
    fn validate_rejects_other_host() {
        for bad in [
            "https://evil.example/basic.ics",
            "https://calendar.google.com.evil.example/basic.ics",
            "https://calendar.google.com@evil.example/basic.ics",
            "https://evil.example/calendar.google.com/basic.ics",
        ] {
            assert!(validate_ics_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn validate_rejects_non_ics_path() {
        assert!(validate_ics_url("https://calendar.google.com/calendar/embed?src=x").is_err());
        assert!(validate_ics_url("https://calendar.google.com/calendar/ical/x/private-0/basic.ics x").is_err());
        assert!(validate_ics_url("").is_err());
    }

    #[test]
    fn validate_error_never_echoes_input() {
        let input = "https://evil.example/private-SECRET/basic.ics";
        let err = validate_ics_url(input).unwrap_err();
        assert_eq!(err, URL_RULE);
        assert!(!err.contains("private-SECRET"));
    }

    #[test]
    fn failkind_codes() {
        let all = [
            (FailKind::NoUrl, "noUrl"),
            (FailKind::Network, "network"),
            (FailKind::Timeout, "timeout"),
            (FailKind::Http(404), "http:404"),
            (FailKind::TooLarge, "tooLarge"),
            (FailKind::NotIcs, "notIcs"),
            (FailKind::Keyring, "keyring"),
            (FailKind::Io, "io"),
        ];
        for (k, code) in all {
            assert_eq!(k.code(), code);
        }
    }

    #[test]
    fn ureq_errors_map_to_kinds() {
        assert_eq!(kind_of(ureq::Error::StatusCode(404)), FailKind::Http(404));
        assert_eq!(kind_of(ureq::Error::BodyExceedsLimit(MAX_BYTES)), FailKind::TooLarge);
        assert_eq!(kind_of(ureq::Error::Timeout(ureq::Timeout::Global)), FailKind::Timeout);
        assert_eq!(kind_of(ureq::Error::HostNotFound), FailKind::Network);
        assert_eq!(kind_of(ureq::Error::RequireHttpsOnly(FAKE.into())), FailKind::Network);
    }
}
