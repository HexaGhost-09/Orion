use std::time::Duration;

use config::EngineConfig;
use eframe::egui;
use embed::OrionEngine;
use layout::Viewport;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;

const HOME: &str = "orion://home";
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
struct Tab {
    title: String,
    url: String,
    draft: String,
    text: String,
    history: Vec<String>,
    position: usize,
    error: Option<String>,
}

impl Tab {
    fn new() -> Self {
        Self {
            title: "New tab".into(),
            url: HOME.into(),
            draft: HOME.into(),
            text: "Welcome to Orion\n\nEnter a website address or search query above.\n\nOrion is an independent Rust browser engine in active development.".into(),
            history: vec![HOME.into()],
            position: 0,
            error: None,
        }
    }
}

enum Action {
    NewTab,
    Close(usize),
    Select(usize),
    Navigate(String),
    Back,
    Forward,
    Reload,
    Home,
    Bookmark,
    Bookmarks,
}

struct Browser {
    engine: Option<OrionEngine>,
    startup_error: Option<String>,
    tabs: Vec<Tab>,
    active: usize,
    bookmarks: Vec<String>,
    show_bookmarks: bool,
    show_history: bool,
    dark: bool,
    status: String,
}

impl Browser {
    fn new() -> Self {
        match OrionEngine::new(EngineConfig::default()) {
            Ok(engine) => Self::with_engine(engine),
            Err(error) => {
                let mut app = Self::with_engine_unavailable();
                app.startup_error = Some(error.to_string());
                app
            }
        }
    }

    fn with_engine(engine: OrionEngine) -> Self {
        Self {
            engine: Some(engine),
            startup_error: None,
            tabs: vec![Tab::new()],
            active: 0,
            bookmarks: Vec::new(),
            show_bookmarks: false,
            show_history: false,
            dark: true,
            status: "Orion preview shell".into(),
        }
    }

    fn with_engine_unavailable() -> Self {
        Self {
            engine: None,
            startup_error: None,
            tabs: vec![Tab::new()],
            active: 0,
            bookmarks: Vec::new(),
            show_bookmarks: false,
            show_history: false,
            dark: true,
            status: "Engine unavailable".into(),
        }
    }

    fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    fn address(input: &str) -> String {
        let value = input.trim();
        if value.is_empty() || value == HOME || value == "about:blank" {
            return if value.is_empty() {
                HOME.into()
            } else {
                value.into()
            };
        }
        if value.contains("://") {
            return value.into();
        }
        if value.contains('.') && !value.contains(' ') {
            return format!("https://{value}");
        }
        format!("https://duckduckgo.com/?q={}", value.replace(' ', "+"))
    }

    fn navigate(&mut self, input: &str, add_history: bool) {
        let target = Self::address(input);
        if target == HOME || target == "about:blank" {
            let tab = self.tab_mut();
            tab.url = target.clone();
            tab.draft = target.clone();
            tab.title = if target == HOME {
                "New tab"
            } else {
                "Blank page"
            }
            .into();
            tab.text = if target == HOME {
                "Welcome to Orion\n\nEnter a website address or search query above.".into()
            } else {
                String::new()
            };
            tab.error = None;
            if add_history {
                self.push_history(&target);
            }
            return;
        }

        let parsed = match self
            .engine
            .as_ref()
            .and_then(|engine| engine.parse_url(&target).ok())
        {
            Some(url) if url.scheme().is_http_or_https() && url.host().is_some() => url,
            _ => {
                self.tab_mut().error =
                    Some("Only valid HTTP and HTTPS addresses are supported.".into());
                return;
            }
        };
        let target = parsed.serialize();
        self.tab_mut().draft = target.clone();
        self.status = "Loading page…".into();

        let result = (|| -> Result<String, String> {
            let client = Client::builder()
                .timeout(Duration::from_secs(20))
                .redirect(Policy::limited(8))
                .user_agent("OrionBrowser/0.1")
                .build()
                .map_err(|error| error.to_string())?;
            let response = client
                .get(&target)
                .send()
                .map_err(|error| error.to_string())?
                .error_for_status()
                .map_err(|error| error.to_string())?;
            if response
                .content_length()
                .is_some_and(|size| size > MAX_BYTES as u64)
            {
                return Err("The document exceeds the 8 MiB preview limit.".into());
            }
            let bytes = response.bytes().map_err(|error| error.to_string())?;
            if bytes.len() > MAX_BYTES {
                return Err("The document exceeds the 8 MiB preview limit.".into());
            }
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        })();

        match result {
            Ok(html) => {
                let rendered = self
                    .engine
                    .as_mut()
                    .expect("engine checked above")
                    .render_html(&html, Viewport::new(1200.0, 900.0));
                match rendered {
                    Ok(page) => {
                        let title = page
                            .document
                            .get_elements_by_tag_name("title")
                            .first()
                            .map(|id| page.document.text_content(*id))
                            .filter(|value| !value.trim().is_empty())
                            .unwrap_or_else(|| target.clone());
                        let text = page
                            .document
                            .get_elements_by_tag_name("body")
                            .first()
                            .map(|id| page.document.text_content(*id))
                            .unwrap_or_else(|| "No readable body text was found.".into());
                        let tab = self.tab_mut();
                        tab.title = title;
                        tab.url = target.clone();
                        tab.draft = target.clone();
                        tab.text = if text.trim().is_empty() {
                            "The document loaded, but Orion extracted no readable text.".into()
                        } else {
                            text
                        };
                        tab.error = None;
                        if add_history {
                            self.push_history(&target);
                        }
                        self.status = "Loaded with Orion preview renderer".into();
                    }
                    Err(error) => self.tab_mut().error = Some(error.to_string()),
                }
            }
            Err(error) => {
                self.tab_mut().error = Some(error);
                self.status = "Navigation failed".into();
            }
        }
    }

    fn push_history(&mut self, target: &str) {
        let tab = self.tab_mut();
        tab.history.truncate(tab.position + 1);
        if tab.history.last().map(String::as_str) != Some(target) {
            tab.history.push(target.into());
            tab.position = tab.history.len() - 1;
        }
    }

    fn back(&mut self) {
        if self.tab().position > 0 {
            let index = self.tab().position - 1;
            let target = self.tab().history[index].clone();
            self.tab_mut().position = index;
            self.navigate(&target, false);
        }
    }

    fn forward(&mut self) {
        if self.tab().position + 1 < self.tab().history.len() {
            let index = self.tab().position + 1;
            let target = self.tab().history[index].clone();
            self.tab_mut().position = index;
            self.navigate(&target, false);
        }
    }

    fn reload(&mut self) {
        let target = self.tab().url.clone();
        self.navigate(&target, false);
    }

    fn close(&mut self, index: usize) {
        if self.tabs.len() == 1 {
            self.tabs[0] = Tab::new();
            self.active = 0;
        } else if index < self.tabs.len() {
            self.tabs.remove(index);
            if self.active >= self.tabs.len() {
                self.active = self.tabs.len() - 1;
            } else if index < self.active {
                self.active -= 1;
            }
        }
    }

    fn shortcut(&mut self, ctx: &egui::Context) {
        let keys = ctx.input(|input| {
            (
                input.modifiers.ctrl && input.key_pressed(egui::Key::T),
                input.modifiers.ctrl && input.key_pressed(egui::Key::W),
                input.modifiers.ctrl && input.key_pressed(egui::Key::R),
                input.modifiers.ctrl && input.key_pressed(egui::Key::L),
                input.modifiers.alt && input.key_pressed(egui::Key::ArrowLeft),
                input.modifiers.alt && input.key_pressed(egui::Key::ArrowRight),
            )
        });
        if keys.0 {
            self.tabs.push(Tab::new());
            self.active = self.tabs.len() - 1;
        } else if keys.1 {
            self.close(self.active);
        } else if keys.2 {
            self.reload();
        } else if keys.4 {
            self.back();
        } else if keys.5 {
            self.forward();
        }
        if keys.3 {
            ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("orion-address")));
        }
    }
}

impl eframe::App for Browser {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shortcut(ctx);
        ctx.set_visuals(if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        let mut action = None;

        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (index, tab) in self.tabs.iter().enumerate() {
                    let name: String = tab.title.chars().take(20).collect();
                    if ui.selectable_label(index == self.active, name).clicked() {
                        action = Some(Action::Select(index));
                    }
                    if ui.small_button("×").clicked() {
                        action = Some(Action::Close(index));
                    }
                }
                if ui.button("+").on_hover_text("New tab · Ctrl+T").clicked() {
                    action = Some(Action::NewTab);
                }
            });
        });

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.tab().position > 0, egui::Button::new("←"))
                    .clicked()
                {
                    action = Some(Action::Back);
                }
                if ui
                    .add_enabled(
                        self.tab().position + 1 < self.tab().history.len(),
                        egui::Button::new("→"),
                    )
                    .clicked()
                {
                    action = Some(Action::Forward);
                }
                if ui.button("↻").on_hover_text("Reload · Ctrl+R").clicked() {
                    action = Some(Action::Reload);
                }
                if ui.button("⌂").clicked() {
                    action = Some(Action::Home);
                }
                let address = &mut self.tab_mut().draft;
                let response = ui.add(
                    egui::TextEdit::singleline(address)
                        .id(egui::Id::new("orion-address"))
                        .hint_text("Search or enter website address")
                        .desired_width(f32::INFINITY),
                );
                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    action = Some(Action::Navigate(address.clone()));
                }
                if ui
                    .button(
                        if self.bookmarks.iter().any(|item| item == &self.tab().url) {
                            "★"
                        } else {
                            "☆"
                        },
                    )
                    .clicked()
                {
                    action = Some(Action::Bookmark);
                }
                if ui.button("⋯").clicked() {
                    action = Some(Action::Bookmarks);
                }
            });
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label("Orion engine · pre-alpha");
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(error) = &self.startup_error {
                ui.heading("Orion could not initialize");
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            } else if self.show_bookmarks {
                ui.heading("Bookmarks");
                if self.bookmarks.is_empty() {
                    ui.label("No bookmarks saved yet.");
                }
                for item in &self.bookmarks {
                    if ui.link(item).clicked() {
                        action = Some(Action::Navigate(item.clone()));
                    }
                }
            } else if self.show_history {
                ui.heading("History");
                for item in self.tab().history.iter().rev() {
                    if ui.link(item).clicked() {
                        action = Some(Action::Navigate(item.clone()));
                    }
                }
            } else if let Some(error) = &self.tab().error {
                ui.heading("This page could not be opened");
                ui.colored_label(egui::Color32::LIGHT_RED, error);
                if ui.button("Try again").clicked() {
                    action = Some(Action::Reload);
                }
            } else if self.tab().url == HOME {
                ui.add_space(90.0);
                ui.vertical_centered(|ui| {
                    ui.heading("Orion");
                    ui.label("An independent browser engine written in Rust.");
                    ui.add_space(12.0);
                    ui.label("Enter a website address or search query above.");
                });
            } else {
                ui.heading(&self.tab().title);
                ui.hyperlink_to(&self.tab().url, &self.tab().url);
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add(egui::Label::new(&self.tab().text).wrap());
                });
            }
        });

        if let Some(action) = action {
            match action {
                Action::NewTab => {
                    self.tabs.push(Tab::new());
                    self.active = self.tabs.len() - 1;
                }
                Action::Close(index) => self.close(index),
                Action::Select(index) => {
                    if index < self.tabs.len() {
                        self.active = index;
                    }
                }
                Action::Navigate(target) => {
                    self.show_bookmarks = false;
                    self.show_history = false;
                    self.navigate(&target, true);
                }
                Action::Back => self.back(),
                Action::Forward => self.forward(),
                Action::Reload => self.reload(),
                Action::Home => self.navigate(HOME, true),
                Action::Bookmark => {
                    let url = self.tab().url.clone();
                    if let Some(index) = self.bookmarks.iter().position(|item| item == &url) {
                        self.bookmarks.remove(index);
                        self.status = "Bookmark removed".into();
                    } else {
                        self.bookmarks.push(url);
                        self.status = "Bookmark saved for this session".into();
                    }
                }
                Action::Bookmarks => {
                    self.show_bookmarks = !self.show_bookmarks;
                    self.show_history = false;
                }
            }
        }
        if ctx.input(|input| input.key_pressed(egui::Key::H) && input.modifiers.ctrl) {
            self.show_history = !self.show_history;
            self.show_bookmarks = false;
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Orion Browser")
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Orion Browser",
        options,
        Box::new(|_cc| Ok(Box::new(Browser::new()))),
    )
}
