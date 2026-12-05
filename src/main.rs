#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod graph;
mod inbox;
mod protocol;
mod session;
mod tray;
use eframe::egui::{self, Color32, RichText};
use std::sync::mpsc;
use zeroize::Zeroize;

const ACCENT: Color32 = Color32::from_rgb(104, 166, 255);

struct App {
    mode: usize,
    cookie: String,
    show_cookie: bool,
    status: String,
    rx: Option<mpsc::Receiver<session::Report>>,
    report: Option<session::Report>,
    consent: bool,
    inbox: inbox::Inbox,
    hex: String,
    #[cfg(windows)]
    tray: Option<tray::Tray>,
    #[cfg(windows)]
    quitting: bool,
}
impl Default for App {
    fn default() -> Self {
        Self {
            mode: 1,
            cookie: String::new(),
            show_cookie: false,
            status: "Chưa kiểm tra phiên.".into(),
            rx: None,
            report: None,
            consent: false,
            inbox: Default::default(),
            #[cfg(windows)]
            tray: None,
            #[cfg(windows)]
            quitting: false,
            hex: "C0 00".into(),
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.cookie.zeroize();
    }
}
impl App {
    fn start_check(&mut self, ctx: &egui::Context) {
        if self.rx.is_some() || !self.consent {
            return;
        }
        self.report = None;
        let session = match session::Session::parse(&self.cookie) {
            Ok(s) => s,
            Err(e) => {
                self.status = e.into();
                return;
            }
        };
        self.cookie.zeroize();
        self.show_cookie = false;
        self.status = format!(
            "Đã nhập {} cookie phù hợp. Đang kiểm tra HTTP...",
            session.count
        );
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(session::check(session));
            ctx.request_repaint();
        });
    }
    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.status = r.summary.clone();
                    self.report = Some(r);
                    self.rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.status = "Tiến trình kiểm tra đã kết thúc bất thường.".into();
                    self.rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }
    fn session_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Kết nối Business Suite");
        ui.add_space(12.0);
        ui.group(|ui| {
            ui.label(RichText::new("Cookie JSON").strong());
            ui.label("Dán mảng cookie của chính tài khoản bạn có quyền sử dụng. Không gửi file cookie cho người khác.");
            ui.checkbox(&mut self.show_cookie,"Hiện nội dung cookie (chỉ tại máy này)");
            ui.add_enabled_ui(self.rx.is_none(),|ui| {
                let editor = if self.show_cookie {
                    egui::TextEdit::multiline(&mut self.cookie).desired_rows(7).hint_text("Dán JSON tại đây")
                } else {
                    egui::TextEdit::singleline(&mut self.cookie).password(true).hint_text("Dán cookie JSON tại đây (ẩn)")
                };
                clear_secret_undo(ui, editor.desired_width(f32::INFINITY).char_limit(512 * 1024));
                ui.horizontal(|ui| {
                    ui.label(format!("{} byte đang nhập",self.cookie.len()));
                    if ui.button("Xóa cookie").clicked() {self.cookie.zeroize(); self.consent=false;}
                });
                ui.checkbox(&mut self.consent,"Tôi có quyền truy cập và cho phép gửi cookie đến business.facebook.com để kiểm tra phiên.");
                if ui.add_enabled(self.consent && !self.cookie.is_empty(),egui::Button::new("Kiểm tra phiên (1 request)" )).clicked() { self.start_check(ui.ctx()); }
            });
            ui.small("Không ghi cookie xuống ổ đĩa, không gửi đến máy chủ của ứng dụng. Nội dung nhập được xóa sau khi chuyển sang tác vụ kiểm tra; thư viện mạng có thể giữ bản sao tạm trong RAM.");
        });
        ui.add_space(12.0);
        ui.group(|ui| {
            ui.label(RichText::new("Kết quả kiểm tra").strong());
            if self.rx.is_some() {
                ui.spinner();
            }
            ui.label(&self.status);
            if let Some(r) = &self.report {
                ui.label(format!(
                    "HTTP: {} · Đọc {} byte{}",
                    r.status
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "—".into()),
                    r.bytes,
                    if r.limited {
                        " (đã giới hạn)"
                    } else {
                        ""
                    }
                ));
                ui.label(format!(
                    "Dấu hiệu trong HTML: {}",
                    if r.markers.is_empty() {
                        "Không thấy".into()
                    } else {
                        r.markers.join(", ")
                    }
                ));
            }
            ui.colored_label(
                ACCENT,
                "HTTP 200 không đồng nghĩa đã đăng nhập hoặc có quyền nhắn tin Fanpage.",
            );
        });
    }
    fn protocol_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Chẩn đoán MQTT offline");
        ui.label(
            "Chỉ nhập gói điều khiển tối đa 4 byte. Không nhập gói xác thực hoặc tin nhắn thật.",
        );
        ui.horizontal(|ui| {
            for v in ["C0 00", "D0 00", "40 02 00 01"] {
                if ui.button(v).clicked() {
                    self.hex = v.into();
                }
            }
        });
        ui.text_edit_singleline(&mut self.hex);
        ui.colored_label(ACCENT, protocol::classify(&self.hex));
        ui.separator();
        ui.label("Gateway: quan sát JSON trong khung binary; cấu trúc phiên và giao thức gửi tin chưa xác minh. Không thử tái sử dụng claims/ambientState.");
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll();
        self.inbox.tick(ctx);
        #[cfg(windows)]
        if let Some(tray) = &self.tray {
            tray.update(ctx, &mut self.quitting);
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("RustInbox").size(23.0).strong().color(ACCENT));
                ui.separator();
                ui.selectable_value(&mut self.mode, 0, "Chẩn đoán cookie");
                ui.selectable_value(&mut self.mode, 1, "Hộp thư");
                ui.selectable_value(&mut self.mode, 2, "MQTT offline");
                #[cfg(windows)]
                if self.tray.is_none() {
                    ui.small("Khay Windows không khả dụng.");
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.mode {
                0 => self.session_ui(ui),
                1 => self.inbox.ui(ui),
                _ => self.protocol_ui(ui),
            });
        });
    }
}
fn clear_secret_undo(ui: &mut egui::Ui, edit: egui::TextEdit<'_>) {
    let mut output = edit.show(ui);
    output.state.clear_undoer();
    output.state.store(ui.ctx(), output.response.id);
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 680.0])
            .with_min_inner_size([650.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "RustInbox",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            // Use Windows' installed font, never redistribute it with the application.
            if let Some(root) = std::env::var_os("WINDIR") {
                if let Ok(data) = std::fs::read(
                    std::path::PathBuf::from(root)
                        .join("Fonts")
                        .join("segoeui.ttf"),
                ) {
                    let mut fonts = egui::FontDefinitions::default();
                    fonts
                        .font_data
                        .insert("system-ui".into(), egui::FontData::from_owned(data).into());
                    fonts
                        .families
                        .entry(egui::FontFamily::Proportional)
                        .or_default()
                        .insert(0, "system-ui".into());
                    cc.egui_ctx.set_fonts(fonts);
                }
            }
            let app = App::default();
            #[cfg(windows)]
            let app = {
                let mut app = app;
                app.tray = tray::Tray::new(&cc.egui_ctx).ok();
                app
            };
            Ok(Box::new(app))
        }),
    )
}
