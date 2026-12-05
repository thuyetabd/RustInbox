#[cfg(windows)]
use eframe::egui;

#[cfg(windows)]
pub struct Tray {
    _icon: tray_icon::TrayIcon,
    events: std::sync::mpsc::Receiver<Action>,
}

#[cfg(windows)]
enum Action {
    Open,
    Quit,
}

#[cfg(windows)]
impl Tray {
    pub fn new(ctx: &egui::Context) -> Result<Self, Box<dyn std::error::Error>> {
        use tray_icon::{
            menu::{Menu, MenuEvent, MenuItem},
            Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
        };
        let mut pixels = Vec::with_capacity(32 * 32 * 4);
        for y in 0..32 {
            for x in 0..32 {
                let white = (7..25).contains(&x) && (9..21).contains(&y)
                    || (9..14).contains(&x) && (21..25).contains(&y);
                pixels.extend(if white {
                    [255, 255, 255, 255]
                } else {
                    [36, 95, 184, 255]
                });
            }
        }
        let icon = Icon::from_rgba(pixels, 32, 32)?;
        let menu = Menu::new();
        let open = MenuItem::new("Mở RustInbox", true, None);
        let quit = MenuItem::new("Thoát", true, None);
        menu.append_items(&[&open, &quit])?;
        let icon = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("RustInbox")
            .with_menu_on_left_click(false)
            .with_menu(Box::new(menu))
            .build()?;

        let (tx, events) = std::sync::mpsc::channel();
        let (menu_tx, menu_ctx) = (tx.clone(), ctx.clone());
        let (open, quit) = (open.id().clone(), quit.id().clone());
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = if event.id == open {
                Action::Open
            } else if event.id == quit {
                Action::Quit
            } else {
                return;
            };
            let _ = menu_tx.send(action);
            menu_ctx.request_repaint();
        }));
        let ctx = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = tx.send(Action::Open);
                ctx.request_repaint();
            }
        }));
        Ok(Self {
            _icon: icon,
            events,
        })
    }

    pub fn update(&self, ctx: &egui::Context, quitting: &mut bool) {
        for action in self.events.try_iter() {
            match action {
                Action::Open => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                Action::Quit => {
                    *quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if !*quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }
}

pub fn notify(_count: usize) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new()
            .summary("RustInbox")
            .body(&format!("Có tin nhắn mới trong {} hội thoại.", _count))
            .show();
    });
}
