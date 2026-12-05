use crate::graph::{self, Connection, Conversation, Message, Page};
use eframe::egui;
use reqwest::blocking::Client;
use std::{
    collections::HashMap,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

const REFRESH: Duration = Duration::from_secs(45);
const ERROR_DELAY: Duration = Duration::from_secs(180);

enum Update {
    Threads(Connection<Conversation>, bool),
    History(Connection<Message>, bool),
    Sent(String),
}

pub struct Inbox {
    client: Option<Client>,
    pages: Vec<Arc<Page>>,
    page_id: String,
    token: Zeroizing<String>,
    selected: usize,
    threads: Vec<Conversation>,
    threads_after: Option<String>,
    older_threads: bool,
    active: Option<usize>,
    messages: Vec<Message>,
    messages_after: Option<String>,
    older_messages: bool,
    draft: String,
    pending: Option<mpsc::Receiver<Result<Update, String>>>,
    status: String,
    enabled: bool,
    refresh_at: Instant,
    latest: HashMap<String, String>,
    latest_time: Option<String>,
    baseline: bool,
}

impl Default for Inbox {
    fn default() -> Self {
        Self {
            client: graph::client().ok(),
            pages: Vec::new(),
            page_id: String::new(),
            token: Zeroizing::new(String::new()),
            selected: 0,
            threads: Vec::new(),
            threads_after: None,
            older_threads: false,
            active: None,
            messages: Vec::new(),
            messages_after: None,
            older_messages: false,
            draft: String::new(),
            pending: None,
            status: String::new(),
            enabled: false,
            refresh_at: Instant::now(),
            latest: HashMap::new(),
            latest_time: None,
            baseline: false,
        }
    }
}

impl Inbox {
    fn start(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce(Client, Arc<Page>) -> Result<Update, String> + Send + 'static,
    ) {
        if self.pending.is_some() {
            return;
        }
        let (Some(client), Some(page)) = (&self.client, self.pages.get(self.selected)) else {
            self.refresh_at = Instant::now() + ERROR_DELAY;
            self.status = "Chưa có kết nối Meta.".into();
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let (client, page, ctx) = (client.clone(), page.clone(), ctx.clone());
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(work(client, page));
            ctx.request_repaint();
        });
    }

    fn load_threads(&mut self, ctx: &egui::Context, after: Option<String>) {
        self.start(ctx, move |client, page| {
            graph::conversations(&client, &page, after.as_deref())
                .map(|data| Update::Threads(data, after.is_some()))
        });
    }

    fn load_history(&mut self, ctx: &egui::Context, after: Option<String>) {
        if let Some(index) = self.active {
            let id = self.threads[index].id.clone();
            self.start(ctx, move |client, page| {
                graph::history(&client, &page, &id, after.as_deref())
                    .map(|data| Update::History(data, after.is_some()))
            });
        }
    }

    fn reset_page(&mut self) {
        self.threads.clear();
        self.threads_after = None;
        self.older_threads = false;
        self.active = None;
        self.messages.clear();
        self.messages_after = None;
        self.older_messages = false;
        self.draft.clear();
        self.latest.clear();
        self.latest_time = None;
        self.baseline = false;
        self.status.clear();
        self.refresh_at = Instant::now();
    }

    fn record_latest(&mut self, threads: &[Conversation]) -> usize {
        let page_id = &self.pages[self.selected].id;
        let mut count = 0;
        let mut latest = HashMap::new();
        for thread in threads {
            let Some(message) = thread.latest_message() else {
                continue;
            };
            let incoming = message
                .from
                .as_ref()
                .is_some_and(|sender| sender.id != *page_id);
            let changed = match self.latest.get(&thread.id) {
                Some(id) => id != &message.id,
                None => self
                    .latest_time
                    .as_ref()
                    .is_none_or(|time| &message.created_time > time),
            };
            if self.baseline && incoming && changed {
                count += 1;
            }
            latest.insert(thread.id.clone(), message.id.clone());
        }
        if let Some(time) = threads
            .iter()
            .filter_map(Conversation::latest_message)
            .map(|message| &message.created_time)
            .max()
            .filter(|time| self.latest_time.as_ref().is_none_or(|prior| *time > prior))
        {
            self.latest_time = Some(time.clone());
        }
        self.latest = latest;
        self.baseline = true;
        count
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.pending {
            let outcome = match rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    Err("Tác vụ Meta đã kết thúc bất thường.".into())
                }
            };
            self.pending = None;
            match outcome {
                Ok(Update::Threads(threads, older)) => {
                    self.refresh_at = Instant::now() + REFRESH;
                    if !older {
                        let count = self.record_latest(&threads.data);
                        if count > 0 {
                            crate::tray::notify(count);
                        }
                    }
                    let prior = self.active.map(|i| &self.threads[i].id);
                    self.active =
                        prior.and_then(|id| threads.data.iter().position(|t| &t.id == id));
                    self.threads_after = threads.next_cursor();
                    self.older_threads = older;
                    self.threads = threads.data;
                    if self.active.is_none() {
                        self.messages.clear();
                        self.messages_after = None;
                        self.older_messages = false;
                        self.draft.clear();
                    }
                    self.status = format!("Đã tải {} hội thoại.", self.threads.len());
                    if self.enabled
                        && !older
                        && !self.older_messages
                        && self
                            .active
                            .and_then(|i| self.threads[i].latest_message())
                            .is_some_and(|latest| {
                                !self.messages.iter().any(|message| message.id == latest.id)
                            })
                    {
                        self.load_history(ctx, None);
                    }
                }
                Ok(Update::History(history, older)) => {
                    self.older_messages = older;
                    self.messages_after = history.next_cursor();
                    self.messages = history.data;
                    self.messages
                        .sort_by(|a, b| a.created_time.cmp(&b.created_time));
                    self.status = format!("Đã tải {} tin nhắn.", self.messages.len());
                }
                Ok(Update::Sent(id)) => {
                    self.draft.clear();
                    self.status =
                        format!("Meta đã xác nhận gửi ({id}). Bấm Tải mới tin nhắn để cập nhật.");
                }
                Err(error) => {
                    self.refresh_at = Instant::now() + ERROR_DELAY;
                    self.status = error;
                }
            }
        }
        if self.pending.is_none() && self.enabled && !self.pages.is_empty() && !self.older_threads {
            let remaining = self.refresh_at.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.load_threads(ctx, None);
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Hộp thư Messenger");
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.collapsing("Thêm Fanpage bằng Page Access Token", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.page_id)
                        .hint_text("ID Fanpage")
                        .char_limit(32),
                );
                crate::clear_secret_undo(
                    ui,
                    egui::TextEdit::singleline(&mut *self.token)
                        .password(true)
                        .hint_text("Page Access Token")
                        .char_limit(4096),
                );
                let id = self.page_id.trim();
                let valid = !id.is_empty()
                    && id.bytes().all(|b| b.is_ascii_digit())
                    && !self.token.trim().is_empty();
                if ui
                    .add_enabled(valid, egui::Button::new("Kết nối Fanpage"))
                    .clicked()
                {
                    let id = id.to_owned();
                    let token = Zeroizing::new(self.token.trim().to_owned());
                    self.token.zeroize();
                    self.page_id.clear();
                    let page = Arc::new(Page { id, token });
                    if let Some(index) = self.pages.iter().position(|p| p.id == page.id) {
                        self.pages[index] = page;
                        self.selected = index;
                    } else {
                        self.selected = self.pages.len();
                        self.pages.push(page);
                    }
                    self.reset_page();
                    self.load_threads(ui.ctx(), None);
                }
            });
            if !self.pages.is_empty() {
                let previous = self.selected;
                ui.horizontal(|ui| {
                    egui::ComboBox::from_label("Fanpage")
                        .selected_text(&self.pages[self.selected].id)
                        .show_ui(ui, |ui| {
                            for (index, page) in self.pages.iter().enumerate() {
                                ui.selectable_value(&mut self.selected, index, &page.id);
                            }
                        });
                    if ui.button("Ngắt Fanpage").clicked() {
                        self.pages.remove(self.selected);
                        self.selected = 0;
                        self.reset_page();
                        if !self.pages.is_empty() {
                            self.load_threads(ui.ctx(), None);
                        }
                    } else if self.selected != previous {
                        self.reset_page();
                        self.load_threads(ui.ctx(), None);
                    }
                });
                ui.checkbox(
                    &mut self.enabled,
                    "Đồng bộ hội thoại mới nhất của Fanpage đang chọn mỗi 45 giây",
                );
            }
        });
        ui.label(&self.status);
        if self.pending.is_some() {
            ui.spinner();
        }
        if self.pages.is_empty() {
            return;
        }

        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.columns(2, |cols| {
                let page_id = self.pages[self.selected].id.clone();
                let left = &mut cols[0];
                left.horizontal(|ui| {
                    if ui.button("Mới nhất").clicked() {
                        self.load_threads(ui.ctx(), None);
                    }
                    if let Some(after) = self.threads_after.clone() {
                        if ui
                            .add_enabled(self.pending.is_none(), egui::Button::new("Trang tiếp"))
                            .clicked()
                        {
                            self.load_threads(ui.ctx(), Some(after));
                        }
                    }
                });
                let mut chosen = None;
                egui::ScrollArea::vertical()
                    .id_salt("threads")
                    .max_height(440.0)
                    .show(left, |left| {
                        for (index, thread) in self.threads.iter().enumerate() {
                            let name = thread
                                .recipient(&page_id)
                                .and_then(|person| person.name.as_deref())
                                .unwrap_or(&thread.id);
                            if left
                                .selectable_label(self.active == Some(index), name)
                                .clicked()
                            {
                                chosen = Some(index);
                            }
                        }
                    });
                if let Some(index) = chosen.filter(|_| self.pending.is_none()) {
                    self.active = Some(index);
                    self.messages.clear();
                    self.messages_after = None;
                    self.older_messages = false;
                    self.draft.clear();
                    self.load_history(left.ctx(), None);
                }

                let right = &mut cols[1];
                let Some(index) = self.active else { return };
                let recipient = self.threads[index]
                    .recipient(&page_id)
                    .map(|p| p.id.clone());
                right.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.pending.is_none(),
                            egui::Button::new("Tải mới tin nhắn"),
                        )
                        .clicked()
                    {
                        self.load_history(ui.ctx(), None);
                    }
                    if let Some(after) = self.messages_after.clone() {
                        if ui
                            .add_enabled(self.pending.is_none(), egui::Button::new("Tin cũ hơn"))
                            .clicked()
                        {
                            self.load_history(ui.ctx(), Some(after));
                        }
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("messages")
                    .max_height(340.0)
                    .stick_to_bottom(true)
                    .show(right, |ui| {
                        for message in &self.messages {
                            ui.small(format!(
                                "{} · {}",
                                message
                                    .from
                                    .as_ref()
                                    .and_then(|p| p.name.as_deref())
                                    .unwrap_or("Không rõ người gửi"),
                                message.created_time
                            ));
                            ui.label(
                                message
                                    .message
                                    .as_deref()
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or("Tin nhắn không có nội dung văn bản"),
                            );
                        }
                    });
                right.add(
                    egui::TextEdit::multiline(&mut self.draft)
                        .desired_rows(3)
                        .char_limit(2000)
                        .hint_text("Trả lời bằng văn bản"),
                );
                if let Some(recipient) = recipient {
                    if right
                        .add_enabled(
                            self.pending.is_none() && !self.draft.trim().is_empty(),
                            egui::Button::new("Gửi trả lời"),
                        )
                        .clicked()
                    {
                        let text = self.draft.trim().to_owned();
                        self.start(right.ctx(), move |client, page| {
                            graph::send(&client, &page, &recipient, &text).map(Update::Sent)
                        });
                    }
                }
            });
        });
    }
}
