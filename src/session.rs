use reqwest::{blocking::Client, header::{HeaderValue, COOKIE, LOCATION}, redirect::Policy};
use serde_json::Value;
use std::{collections::BTreeMap, io::Read, time::{Duration, SystemTime, UNIX_EPOCH}};
use zeroize::Zeroizing;

const TARGET: &str = "https://business.facebook.com/latest/inbox/all";
const HOST: &str = "business.facebook.com";
const PATH: &str = "/latest/inbox/all";
const MAX_BODY: u64 = 8 * 1024 * 1024;

// Only the two session cookies required for this diagnostic are mandatory;
// other applicable Facebook cookies are accepted. Never display values.
fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}
fn valid_value(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, 0x21 | 0x23..=0x2b | 0x2d..=0x3a | 0x3c..=0x5b | 0x5d..=0x7e))
}
fn path_matches(p: &str) -> bool {
    p.starts_with('/') && (PATH == p || (PATH.starts_with(p) && (p.ends_with('/') || PATH.as_bytes().get(p.len()) == Some(&b'/'))))
}
fn domain_matches(domain: &str, host_only: bool) -> bool {
    let d = domain.trim_start_matches('.').to_ascii_lowercase();
    if d != "facebook.com" && !d.ends_with(".facebook.com") { return false; }
    HOST == d || (!host_only && HOST.ends_with(&format!(".{d}")))
}
fn now() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() }

pub struct Session { header: Zeroizing<String>, pub count: usize }
impl Session {
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        if raw.len() > 512 * 1024 { return Err("JSON quá lớn (tối đa 512 KB)."); }
        let v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
            .map_err(|_| "JSON không hợp lệ. Hãy dán JSON gốc từ tiện ích xuất cookie, không sao chép qua bản Markdown hoặc HTML.")?;
        let items = v.as_array().or_else(|| v.get("cookies").and_then(Value::as_array))
            .ok_or("Cần mảng cookie JSON hoặc object chứa mảng cookies.")?;
        let mut entries: BTreeMap<String, (usize, Zeroizing<String>)> = BTreeMap::new();
        for c in items {
            let Some(name) = c.get("name").or_else(|| c.get("key")).and_then(Value::as_str) else { continue; };
            let Some(value) = c.get("value").and_then(Value::as_str) else { continue; };
            let Some(domain) = c.get("domain").and_then(Value::as_str) else { continue; };
            let path = c.get("path").and_then(Value::as_str).unwrap_or("/");
            let host_only = c.get("hostOnly").and_then(Value::as_bool).unwrap_or(false);
            if !domain_matches(domain, host_only) || !path_matches(path) { continue; }
            // Partitioned cookies cannot safely be replayed without their original partition context.
            if c.get("partitionKey").is_some_and(|v| !v.is_null()) || c.get("partitioned").and_then(Value::as_bool) == Some(true) { continue; }
            let expiry = c.get("expirationDate").or_else(|| c.get("expires")).and_then(Value::as_f64);
            if expiry.is_some_and(|e| e > 0.0 && e <= now()) { continue; }
            if !valid_name(name) || !valid_value(value) {
                match name {
                    "c_user" => return Err("Cookie c_user có ký tự không hợp lệ. Hãy xuất lại JSON."),
                    "xs" => return Err("Cookie xs có ký tự không hợp lệ. Hãy xuất lại JSON."),
                    _ => continue,
                }
            }
            if entries.get(name).is_some_and(|(len, _)| *len >= path.len()) { continue; }
            entries.insert(name.to_owned(), (path.len(), Zeroizing::new(value.to_owned())));
        }
        for name in ["c_user", "xs"] {
            if !entries.get(name).is_some_and(|(_, v)| !v.is_empty()) { return Err("Thiếu c_user hoặc xs còn hạn và phù hợp domain Business Suite."); }
        }
        let mut header = Zeroizing::new(String::new());
        for (name, (_, value)) in &entries {
            if !header.is_empty() { header.push_str("; "); }
            header.push_str(name); header.push('='); header.push_str(value.as_str());
        }
        if header.len() > 32 * 1024 { return Err("Cookie header quá lớn."); }
        Ok(Self { header, count: entries.len() })
    }
}

#[derive(Clone)]
pub struct Report {
    pub status: Option<u16>,
    pub summary: String,
    pub bytes: usize,
    pub markers: Vec<&'static str>,
    pub limited: bool,
}
fn failure(msg: &str) -> Report { Report { status: None, summary: msg.into(), bytes: 0, markers: vec![], limited: false } }

// Explicit, one-shot, read-only request. No redirects, no proxies configured
// from the environment, no raw responses or session values in output.
pub fn check(session: Session) -> Report {
    let client = match Client::builder().redirect(Policy::none()).no_proxy()
        .connect_timeout(Duration::from_secs(8)).timeout(Duration::from_secs(25))
        .user_agent("RustInbox/0.2.1 (local session diagnostic)").build() {
        Ok(c) => c, Err(_) => return failure("Không tạo được HTTP client."),
    };
    let mut h = match HeaderValue::from_str(session.header.as_str()) { Ok(h) => h, Err(_) => return failure("Cookie header không hợp lệ.") };
    h.set_sensitive(true);
    let response = match client.get(TARGET).header(COOKIE, h).send() {
        Ok(r) => r,
        Err(e) => return failure(if e.is_timeout() { "Hết thời gian kết nối." } else { "Không kết nối được Meta (DNS, TLS hoặc mạng)." }),
    };
    drop(session);
    let status = response.status();
    let mut r = Report { status: Some(status.as_u16()), summary: String::new(), bytes: 0, markers: vec![], limited: false };
    if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
        let location = response.headers().get(LOCATION).and_then(|value| value.to_str().ok());
        r.summary = redirect_summary(response.url(), location).into();
        return r;
    }
    if !status.is_success() { r.summary = "Meta không trả HTTP thành công; không tự thử lại.".into(); return r; }
    let mut body = Vec::new();
    if response.take(MAX_BODY + 1).read_to_end(&mut body).is_err() { r.summary = "Không đọc hết phản hồi trong giới hạn thời gian.".into(); return r; }
    r.limited = body.len() as u64 > MAX_BODY;
    r.bytes = body.len();
    body.truncate(MAX_BODY as usize);
    let text = String::from_utf8_lossy(&body);
    for m in ["BizInbox", "BizKitContextCardAutoCaptureLeadQuery", "BizInboxSuggestionBarQuery", "Lightspeed", "LightSpeed", "edge-chat.facebook.com", "gateway.facebook.com", "__bbox", "Relay"] {
        if text.contains(m) { r.markers.push(m); }
    }
    r.summary = if text.contains("name=\"email\"") && text.contains("name=\"pass\"") {
        "Phản hồi có dấu hiệu trang đăng nhập. Phiên chưa được xác nhận."
    } else if text.contains("BizInbox") || text.contains("BizKit") {
        "Có dấu hiệu mã trang Business Suite. Chưa xác minh quyền Fanpage hoặc phiên nhắn tin."
    } else { "Đã nhận HTTP thành công. Chưa đủ bằng chứng xác nhận đăng nhập hoặc quyền Inbox." }.into();
    r
}

// Report only a category. Location can contain account identifiers and secrets.
fn redirect_summary(base: &reqwest::Url, location: Option<&str>) -> &'static str {
    let Some(target) = location.filter(|value| !value.trim().is_empty())
        .and_then(|value| base.join(value).ok()) else {
        return "Meta trả về chuyển hướng nhưng không có đích hợp lệ để chẩn đoán.";
    };
    let host = target.host_str().unwrap_or_default();
    if target.scheme() != "https" || (host != "facebook.com" && !host.ends_with(".facebook.com")) {
        return "Đích chuyển hướng nằm ngoài HTTPS của Facebook. Phiên chưa được xác minh.";
    }
    let first_segment = target.path().trim_start_matches('/').split('/').next().unwrap_or_default();
    match first_segment {
        "login" | "login.php" | "recover" => "Meta chuyển tới trang đăng nhập hoặc khôi phục. Hãy mở Business Suite trong trình duyệt để kiểm tra phiên và xuất cookie mới nếu cần.",
        "checkpoint" | "checkpoint.php" | "two_factor" => "Meta yêu cầu xác minh bảo mật. Hãy hoàn tất bước đó trong trình duyệt rồi xuất cookie mới.",
        _ if host == HOST => "Meta chuyển sang một trang khác trong Business Suite. HTTP 302 chưa xác nhận phiên hoặc quyền Fanpage. Hãy mở Inbox trong trình duyệt để xem trang đích.",
        _ => "Meta chuyển sang một trang Facebook khác. Hãy mở Inbox trong trình duyệt để biết Meta yêu cầu bước nào.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn categorizes_relative_and_absolute_redirects_without_exposing_location() {
        let base = reqwest::Url::parse(TARGET).unwrap();
        for (location, expected) in [
            (Some("/login.php?next=/inbox"), "đăng nhập"),
            (Some("https://www.facebook.com/checkpoint/?ref=example"), "xác minh bảo mật"),
            (Some("/latest/inbox/?next=/login.php"), "trang khác trong Business Suite"),
            (Some("https://www.facebook.com/settings"), "trang Facebook khác"),
            (Some("https://facebook.com.example.com/login"), "ngoài HTTPS"),
            (None, "không có đích hợp lệ"),
        ] {
            let summary = redirect_summary(&base, location);
            assert!(summary.contains(expected));
            assert!(!summary.contains("example"));
        }
    }

    const GOOD: &str = r#"[{"name":"c_user","value":"fake-user","domain":".facebook.com"},{"key":"xs","value":"fake-session","domain":".facebook.com"}]"#;
    #[test] fn accepts_synthetic_cookie_array() { let s=Session::parse(GOOD).unwrap(); assert_eq!(s.count,2); assert!(s.header.contains("c_user=fake-user")); }
    #[test] fn rejects_foreign_domain() { assert!(Session::parse(&GOOD.replace(".facebook.com","evilfacebook.com")).is_err()); }
    #[test] fn rejects_wrong_path() { assert!(!path_matches("/messages")); assert!(path_matches("/latest")); assert!(!path_matches("/late")); }
    #[test] fn rejects_host_only_parent() { assert!(!domain_matches("facebook.com",true)); assert!(domain_matches("business.facebook.com",true)); }
    #[test]
    fn skips_optional_cookie_with_json_value() {
        let mut cookies: Value = serde_json::from_str(GOOD).unwrap();
        cookies.as_array_mut().unwrap().push(serde_json::json!({
            "name": "alsfid", "domain": ".facebook.com", "value": r#"{"id":"example"}"#
        }));
        let session = Session::parse(&cookies.to_string()).unwrap();
        assert_eq!(session.count, 2);
        assert!(!session.header.contains("alsfid"));
    }

    #[test]
    fn accepts_multiline_export_with_bom() {
        let cookies: Value = serde_json::from_str(GOOD).unwrap();
        let pretty = format!("\u{feff}{}", serde_json::to_string_pretty(&cookies).unwrap());
        assert_eq!(Session::parse(&pretty).unwrap().count, 2);
    }

    #[test] fn rejects_header_injection() { assert!(Session::parse(&GOOD.replace("fake-session","bad;injected=x")).is_err()); }
    #[test] fn accepts_wrapper() { assert!(Session::parse(&format!("{{\"cookies\":{GOOD}}}")).is_ok()); }
    #[test] fn rejects_expired() { let v=GOOD.replace("\"value\":\"fake-session\"", "\"value\":\"fake-session\",\"expirationDate\":1"); assert!(Session::parse(&v).is_err()); }
}
