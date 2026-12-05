use reqwest::blocking::{Client, RequestBuilder};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::json;
use std::{io::Read, time::Duration};
use zeroize::Zeroizing;

const GRAPH: &str = "https://graph.facebook.com/v25.0";
const MAX_RESPONSE: u64 = 2 * 1024 * 1024;

pub struct Page {
    pub id: String,
    pub token: Zeroizing<String>,
}

#[derive(Deserialize)]
pub struct Connection<T> {
    pub data: Vec<T>,
    paging: Option<Paging>,
}

impl<T> Connection<T> {
    pub fn next_cursor(&self) -> Option<String> {
        let paging = self.paging.as_ref()?;
        if paging.has_next {
            return paging.cursors.as_ref()?.after.clone();
        }
        None
    }
}

#[derive(Deserialize)]
struct Paging {
    #[serde(default, rename = "next", deserialize_with = "has_next")]
    has_next: bool,
    cursors: Option<Cursors>,
}

fn has_next<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Option::<serde::de::IgnoredAny>::deserialize(deserializer).map(|next| next.is_some())
}

#[derive(Deserialize)]
struct Cursors {
    after: Option<String>,
}

#[derive(Deserialize)]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
}

#[derive(Deserialize)]
pub struct Conversation {
    pub id: String,
    pub participants: Option<Connection<Person>>,
    pub messages: Option<Connection<Message>>,
}

impl Conversation {
    pub fn latest_message(&self) -> Option<&Message> {
        self.messages.as_ref()?.data.first()
    }

    pub fn recipient(&self, page: &str) -> Option<&Person> {
        let mut people = self
            .participants
            .as_ref()?
            .data
            .iter()
            .filter(|p| p.id != page);
        let recipient = people.next()?;
        people.next().is_none().then_some(recipient)
    }
}

#[derive(Deserialize)]
pub struct Message {
    pub id: String,
    pub from: Option<Person>,
    pub message: Option<String>,
    pub created_time: String,
}

#[derive(Deserialize)]
struct SendResponse {
    message_id: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: ErrorCode,
}

#[derive(Deserialize)]
struct ErrorCode {
    code: u32,
}

pub fn client() -> Result<Client, reqwest::Error> {
    Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .gzip(true)
        .brotli(true)
        .deflate(true)
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()
}

fn execute<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, String> {
    let response = request
        .send()
        .map_err(|_| "Không thể hoàn tất yêu cầu tới Meta.".to_owned())?;
    let status = response.status();
    let mut body = Zeroizing::new(Vec::new());
    response
        .take(MAX_RESPONSE + 1)
        .read_to_end(&mut body)
        .map_err(|_| "Không đọc được phản hồi Meta.".to_owned())?;
    if body.len() as u64 > MAX_RESPONSE {
        return Err("Phản hồi Meta vượt giới hạn 2 MiB.".into());
    }
    if !status.is_success() {
        let code = serde_json::from_slice::<ErrorBody>(&body)
            .ok()
            .map(|e| e.error.code);
        return Err(match code {
            Some(code) => format!("Meta trả về HTTP {} (mã {code}).", status.as_u16()),
            None => format!("Meta trả về HTTP {}.", status.as_u16()),
        });
    }
    serde_json::from_slice(&body).map_err(|_| "Phản hồi Meta thiếu dữ liệu cần thiết.".to_owned())
}

fn edge(client: &Client, object: &str, edge: &str) -> Result<RequestBuilder, String> {
    if object.is_empty()
        || !object
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("ID Meta không hợp lệ.".into());
    }
    Ok(client.get(format!("{GRAPH}/{object}/{edge}")))
}

fn cursor(request: RequestBuilder, after: Option<&str>) -> RequestBuilder {
    match after {
        Some(after) => request.query(&[("after", after)]),
        None => request,
    }
}

pub fn conversations(
    client: &Client,
    page: &Page,
    after: Option<&str>,
) -> Result<Connection<Conversation>, String> {
    let request = edge(client, &page.id, "conversations")?
        .bearer_auth(page.token.as_str())
        .query(&[
            ("platform", "messenger"),
            (
                "fields",
                "id,participants{id,name},messages.limit(1){id,from,message,created_time}",
            ),
            ("limit", "25"),
        ]);
    execute(cursor(request, after))
}

pub fn history(
    client: &Client,
    page: &Page,
    thread: &str,
    after: Option<&str>,
) -> Result<Connection<Message>, String> {
    let request = edge(client, thread, "messages")?
        .bearer_auth(page.token.as_str())
        .query(&[("fields", "id,from,message,created_time"), ("limit", "30")]);
    execute(cursor(request, after))
}

pub fn send(client: &Client, page: &Page, recipient: &str, text: &str) -> Result<String, String> {
    let response: SendResponse = execute(
        client
            .post(format!("{GRAPH}/{}/messages", page.id))
            .bearer_auth(page.token.as_str())
            .json(&json!({
                "recipient": {"id": recipient},
                "messaging_type": "RESPONSE",
                "message": {"text": text}
            })),
    )
    .map_err(|error| format!("{error} Chưa xác nhận gửi. Kiểm tra lịch sử trước khi gửi lại."))?;
    Ok(response.message_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_a_single_page_scoped_recipient() {
        let conversation: Conversation = serde_json::from_value(json!({
            "id": "t_123",
            "participants": {"data": [{"id": "10"}, {"id": "20", "name": "Customer"}]}
        }))
        .unwrap();
        assert_eq!(conversation.recipient("10").unwrap().id, "20");
        assert!(conversation.recipient("30").is_none());
    }

    #[test]
    fn only_uses_a_cursor_when_the_connection_has_a_next_page() {
        for (paging, expected) in [
            (json!({"cursors": {"after": "end"}}), None),
            (
                json!({"next": "https://graph.facebook.com/", "cursors": {"after": "next"}}),
                Some("next"),
            ),
        ] {
            let connection: Connection<Message> =
                serde_json::from_value(json!({"data": [], "paging": paging})).unwrap();
            assert_eq!(connection.next_cursor().as_deref(), expected);
        }
    }
}
