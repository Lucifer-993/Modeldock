//! ModelDock — Rust desktop control center for llama.cpp.
//! Folders live next to the exe: llama.cpp\, models\, downloads\
//! Same structure as the Python app. Nothing downloads until the user presses a button.

mod core;

use core::*;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

// ---------- icon (embedded into the exe window) ----------
const ICON_PNG: &[u8] = include_bytes!("../icon_512.png");

// ---------- palette (professional dark, green as accent only) ----------
const COL_BG: egui::Color32 = egui::Color32::from_rgb(0x06, 0x08, 0x07);
const COL_PANEL: egui::Color32 = egui::Color32::from_rgb(0x0e, 0x12, 0x10);
const COL_PANEL2: egui::Color32 = egui::Color32::from_rgb(0x0a, 0x0d, 0x0b);
const COL_INSET: egui::Color32 = egui::Color32::from_rgb(0x05, 0x07, 0x06);
const COL_LINE: egui::Color32 = egui::Color32::from_rgb(0x24, 0x35, 0x2b);
const COL_GREEN: egui::Color32 = egui::Color32::from_rgb(0x17, 0xa8, 0x5e);
const COL_GREEN_DEEP: egui::Color32 = egui::Color32::from_rgb(0x0d, 0x7a, 0x42);
const COL_RED: egui::Color32 = egui::Color32::from_rgb(0xb3, 0x35, 0x2c);
const COL_TEXT: egui::Color32 = egui::Color32::from_rgb(0xf2, 0xf5, 0xf3);
const COL_DIM: egui::Color32 = egui::Color32::from_rgb(0xa8, 0xb8, 0xae);
const COL_ACCENT: egui::Color32 = egui::Color32::from_rgb(0x2f, 0xe0, 0x8a);
const COL_AMBER: egui::Color32 = egui::Color32::from_rgb(0xe8, 0xb3, 0x4b);
const COL_ERR: egui::Color32 = egui::Color32::from_rgb(0xff, 0x7a, 0x72);
const COL_BTN: egui::Color32 = egui::Color32::from_rgb(0x1b, 0x24, 0x20);
const COL_SIDE: egui::Color32 = egui::Color32::from_rgb(0x09, 0x0c, 0x0a);
const COL_SEL: egui::Color32 = egui::Color32::from_rgb(0x14, 0x24, 0x1b);

fn thousands(n: u32) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*b as char);
    }
    out
}

fn parse_u32(text: &str, default: u32) -> u32 {
    text.trim().parse::<u32>().unwrap_or(default)
}

fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
}

fn install_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    // Global text styles — larger, clear sizes.
    let mut ts = style.text_styles.clone();
    ts.insert(egui::TextStyle::Body, egui::FontId::new(15.0, egui::FontFamily::Proportional));
    ts.insert(egui::TextStyle::Button, egui::FontId::new(14.0, egui::FontFamily::Proportional));
    ts.insert(egui::TextStyle::Small, egui::FontId::new(12.0, egui::FontFamily::Proportional));
    ts.insert(egui::TextStyle::Monospace, egui::FontId::new(13.0, egui::FontFamily::Monospace));
    ts.insert(egui::TextStyle::Heading, egui::FontId::new(22.0, egui::FontFamily::Proportional));
    ts.insert(egui::TextStyle::Name("title".into()), egui::FontId::new(24.0, egui::FontFamily::Proportional));
    style.text_styles = ts;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 9.0);
    style.spacing.scroll.bar_width = 12.0;
    style.spacing.scroll.handle_min_length = 40.0;
    style.spacing.scroll.floating_width = 9.0;
    style.spacing.scroll.floating_allocated_width = 12.0;

    let mut v = egui::Visuals::dark();
    v.panel_fill = COL_BG;
    v.window_fill = COL_PANEL;
    v.faint_bg_color = COL_PANEL2;
    v.extreme_bg_color = COL_INSET; // text edits, scroll areas: always dark
    v.code_bg_color = COL_INSET;
    v.override_text_color = Some(COL_TEXT);
    v.selection.bg_fill = COL_SEL;
    v.selection.stroke = egui::Stroke::new(1.0_f32, COL_ACCENT);
    v.hyperlink_color = COL_ACCENT;
    v.warn_fg_color = COL_AMBER;
    v.error_fg_color = COL_ERR;
    v.widgets.noninteractive.bg_fill = COL_PANEL;
    v.widgets.noninteractive.weak_bg_fill = COL_PANEL2;
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, COL_TEXT);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, COL_LINE);
    v.widgets.noninteractive.expansion = 1.0;
    v.widgets.inactive.bg_fill = COL_BTN;
    v.widgets.inactive.weak_bg_fill = COL_BTN;
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, COL_TEXT);
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, COL_LINE);
    v.widgets.hovered.bg_fill = egui::Color32::from_rgb(0x24, 0x30, 0x28);
    v.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(0x24, 0x30, 0x28);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, COL_TEXT);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, COL_GREEN_DEEP);
    v.widgets.active.bg_fill = COL_SEL;
    v.widgets.active.weak_bg_fill = COL_SEL;
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, COL_ACCENT);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.5_f32, COL_GREEN);
    v.window_rounding = egui::Rounding::same(12.0);
    v.window_stroke = egui::Stroke::new(1.0_f32, COL_LINE);
    v.menu_rounding = egui::Rounding::same(8.0);
    style.visuals = v;
    ctx.set_style(style);
}

// ---------- buttons (strong, rounded fill, like CSS) ----------
fn strong_btn(text: &str, kind: &str) -> egui::Button<'static> {
    let (fill, fg) = match kind {
        "go" => (COL_GREEN, egui::Color32::from_rgb(0x04, 0x14, 0x0a)),
        "stop" => (COL_RED, egui::Color32::WHITE),
        _ => (COL_BTN, COL_TEXT),
    };
    egui::Button::new(egui::RichText::new(text).color(fg).strong())
        .fill(fill)
        .stroke(egui::Stroke::new(1.5_f32, fill))
        .rounding(egui::Rounding::same(10.0))
        .min_size(egui::vec2(0.0, 36.0))
}

fn std_btn(text: &str) -> egui::Button<'static> {
    strong_btn(text, "std")
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(COL_PANEL)
        .stroke(egui::Stroke::new(1.0_f32, COL_LINE))
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::same(16.0))
}

fn card_header(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.label(egui::RichText::new(title).color(COL_TEXT).strong().size(16.0));
    if !hint.is_empty() {
        ui.label(egui::RichText::new(hint).color(COL_DIM).size(13.0));
    }
    ui.add_space(10.0);
}

// One real card: header + body inside one bordered Frame. Content can never
// render outside the border again.
fn card(ui: &mut egui::Ui, title: &str, hint: &str, body: impl FnOnce(&mut egui::Ui)) {
    card_frame().show(ui, |ui| {
        card_header(ui, title, hint);
        body(ui);
    });
    ui.add_space(14.0);
}

fn value_box(ui: &mut egui::Ui, value: &str) {
    egui::Frame::none()
        .fill(COL_INSET)
        .stroke(egui::Stroke::new(1.0_f32, COL_LINE))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
        .show(ui, |ui| {
            ui.set_min_width(440.0);
            ui.label(egui::RichText::new(value).color(COL_TEXT).monospace().size(14.0));
        });
}

fn copy_to_clipboard(ui: &egui::Ui, text: &str) {
    ui.ctx().copy_text(text.to_string());
}

fn folder_row(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(egui::RichText::new(label).color(COL_DIM).size(12.0));
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width() - 118.0).font(egui::TextStyle::Monospace));
        if ui.add(std_btn("Browse...")).clicked() {
            if let Some(picked) = rfd::FileDialog::new().pick_folder() {
                *value = picked.to_string_lossy().to_string();
            }
        }
    });
}

fn num_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(egui::RichText::new(label).color(COL_DIM).size(12.0));
    ui.add(egui::TextEdit::singleline(value).desired_width(150.0).font(egui::TextStyle::Monospace));
}

fn text_field(ui: &mut egui::Ui, label: &str, value: &mut String, secret: bool) {
    ui.label(egui::RichText::new(label).color(COL_DIM).size(12.0));
    ui.add(egui::TextEdit::singleline(value).password(secret).desired_width(220.0).font(egui::TextStyle::Monospace));
}

fn combo_field(ui: &mut egui::Ui, value: &mut String, options: &[String]) {
    egui::ComboBox::from_id_salt(format!("{}|{:p}", value, value))
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for opt in options {
                ui.selectable_value(value, opt.clone(), opt.clone());
            }
        });
}

// ---------- page / dialog state ----------
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Connect,
    Chat,
    Engine,
    Models,
    Logs,
}

struct DlState {
    running: bool,
    done: u64,
    total: u64,
    label: String,
}

#[derive(Clone)]
struct Confirm {
    title: String,
    body: String,
    action: ConfirmAction,
}

#[derive(Clone, Copy, PartialEq)]
enum ConfirmAction {
    DownloadEngine,
}

#[derive(Clone)]
struct EditState {
    engine: String,
    models_folder: String,
    port: String,
    context: String,
    threads: String,
    parallel: String,
    gpu_layers: String,
    flash_attn: String,
    api_key: String,
    enforce_key: bool,
    mode: String,
    remote_name: String,
    remote_model: String,
    remote_url: String,
    remote_key: String,
    remote_context: String,
    remote_output: String,
    profile_name: String,
    profile_sel: String,
}

impl EditState {
    fn from_settings(s: &Settings, profiles: &Profiles) -> Self {
        let first_profile = profiles.keys().next().cloned().unwrap_or_default();
        EditState {
            engine: s.engine.clone(),
            models_folder: s.models_folder.clone(),
            port: s.port.to_string(),
            context: s.context.to_string(),
            threads: s.threads.to_string(),
            parallel: s.parallel.to_string(),
            gpu_layers: s.gpu_layers.to_string(),
            flash_attn: s.flash_attn.clone(),
            api_key: s.api_key.clone(),
            enforce_key: s.enforce_key,
            mode: s.mode.clone(),
            remote_name: s.remote_name.clone(),
            remote_model: s.remote_model.clone(),
            remote_url: s.remote_url.clone(),
            remote_key: s.remote_key.clone(),
            remote_context: s.remote_context.to_string(),
            remote_output: s.remote_output.to_string(),
            profile_name: String::new(),
            profile_sel: first_profile,
        }
    }

    fn apply_to(&self, s: &mut Settings) {
        s.engine = self.engine.trim().to_string();
        s.models_folder = self.models_folder.trim().to_string();
        s.port = parse_u32(&self.port, 8080);
        s.context = parse_u32(&self.context, 16384);
        s.threads = parse_u32(&self.threads, 0);
        s.parallel = parse_u32(&self.parallel, 1);
        s.gpu_layers = parse_u32(&self.gpu_layers, 0);
        s.flash_attn = self.flash_attn.clone();
        s.api_key = self.api_key.trim().to_string();
        s.enforce_key = self.enforce_key;
        s.mode = self.mode.clone();
        s.remote_name = self.remote_name.clone();
        s.remote_model = self.remote_model.trim().to_string();
        s.remote_url = self.remote_url.trim().to_string();
        s.remote_key = self.remote_key.trim().to_string();
        s.remote_context = parse_u32(&self.remote_context, 128000);
        s.remote_output = parse_u32(&self.remote_output, 8192);
        s.clamp();
    }
}

// Chat result arrives on its own channel (not disguised as a log line).
enum ChatMsg {
    Reply(String, f64),
    Err(String),
}

struct App {
    settings: Settings,
    profiles: Profiles,
    server: Server,
    page: Page,
    icon_tex: Option<egui::TextureHandle>,
    // chat
    chat_input: String,
    chat_out: String,
    chat_busy: bool,
    chat_rx: Option<mpsc::Receiver<ChatMsg>>,
    // logs
    log_lines: Vec<String>,
    log_tx: mpsc::Sender<String>,
    log_rx: mpsc::Receiver<String>,
    auto_scroll: bool,
    // ready wait
    ready_rx: Option<mpsc::Receiver<bool>>,
    // download
    dl: DlState,
    dl_rx: Option<mpsc::Receiver<(u64, u64)>>,
    dl_done_rx: Option<mpsc::Receiver<Result<String, String>>>,
    // dialogs
    show_settings: bool,
    show_guide: bool,
    confirm: Option<Confirm>,
    toast: Option<(String, Instant)>,
    // settings dialog working copy
    edit: Option<EditState>,
    reveal_key: bool,
    reveal_api: bool,
    last_tick: Instant,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        // Create default folders next to the app (portable structure).
        let _ = std::fs::create_dir_all(PathBuf::from(&settings.engine));
        let _ = std::fs::create_dir_all(PathBuf::from(&settings.models_folder));
        let _ = std::fs::create_dir_all(downloads_dir());
        settings.save();

        install_theme(&cc.egui_ctx);

        // Decode the embedded icon once for the sidebar logo.
        let icon_tex = load_icon_texture(&cc.egui_ctx);

        let (log_tx, log_rx) = mpsc::channel::<String>();
        App {
            settings,
            profiles: load_profiles(),
            server: Server::default(),
            page: Page::Home,
            icon_tex,
            chat_input: String::new(),
            chat_out: "Reply will show here.".to_string(),
            chat_busy: false,
            chat_rx: None,
            log_lines: Vec::new(),
            log_tx,
            log_rx,
            auto_scroll: true,
            ready_rx: None,
            dl: DlState { running: false, done: 0, total: 0, label: "Not started yet.".to_string() },
            dl_rx: None,
            dl_done_rx: None,
            show_settings: false,
            show_guide: false,
            confirm: None,
            toast: None,
            edit: None,
            reveal_key: false,
            reveal_api: false,
            last_tick: Instant::now(),
        }
    }

    fn engine_dir(&self) -> PathBuf {
        let v = self.settings.engine.trim();
        if v.is_empty() { default_engine_dir() } else { PathBuf::from(v) }
    }
    fn models_dir(&self) -> PathBuf {
        let v = self.settings.models_folder.trim();
        if v.is_empty() { default_models_dir() } else { PathBuf::from(v) }
    }
    fn exe_path(&self) -> PathBuf {
        self.engine_dir().join("llama-server.exe")
    }
    fn engine_installed(&self) -> bool {
        self.exe_path().is_file()
    }
    fn models(&self) -> Vec<ModelInfo> {
        list_models(&self.models_dir())
    }

    fn warnings(&self) -> Vec<String> {
        let mut w = Vec::new();
        if !self.engine_installed() {
            w.push(format!("Engine not found: {}. Open Setup — llama.cpp engine.", self.exe_path().display()));
        }
        if !self.models_dir().is_dir() {
            w.push(format!("Models folder not found: {}. Use Browse to pick it.", self.models_dir().display()));
        } else if self.models().is_empty() {
            w.push("No .gguf models in the models folder.".to_string());
        }
        w
    }

    fn log(&self, line: &str) {
        append_log(line);
        let _ = self.log_tx.send(line.to_string());
    }

    fn toast(&mut self, msg: &str) {
        self.toast = Some((msg.to_string(), Instant::now()));
    }

    fn refresh_models(&mut self) {
        let models = self.models();
        let names: Vec<String> = models.iter().map(|m| m.name.clone()).collect();
        let cur = self.settings.model.trim().to_string();
        if !names.contains(&cur) {
            if let Some(first) = names.first() {
                self.settings.model = first.clone();
                self.settings.save();
            }
        }
    }

    fn start_server(&mut self) {
        if self.server.is_running() {
            self.toast("Server is already running.");
            return;
        }
        let (ready_tx, ready_rx) = mpsc::channel::<bool>();
        match self.server.start(&self.settings, self.log_tx.clone(), ready_tx) {
            Ok(()) => {
                self.ready_rx = Some(ready_rx);
                self.settings.save();
            }
            Err(e) => {
                self.toast(&e);
                self.log(&format!("[app] {}", e));
            }
        }
    }

    fn stop_server(&mut self) {
        self.server.stop();
        self.ready_rx = None;
        self.toast("Server stopped.");
    }

    fn start_download(&mut self) {
        let (prog_tx, prog_rx) = mpsc::channel::<(u64, u64)>();
        let (done_tx, done_rx) = mpsc::channel::<Result<String, String>>();
        let engine_dir = self.engine_dir();
        let log_tx = self.log_tx.clone();
        std::thread::spawn(move || {
            let res = install_engine(&engine_dir, &prog_tx, &log_tx);
            let _ = done_tx.send(res);
        });
        self.dl_rx = Some(prog_rx);
        self.dl_done_rx = Some(done_rx);
        self.dl.running = true;
        self.dl.done = 0;
        self.dl.total = 0;
        self.dl.label = "Finding the latest build…".to_string();
    }

    fn pump_channels(&mut self) {
        // logs (real server output + real [app] lines only)
        while let Ok(line) = self.log_rx.try_recv() {
            append_log(&line);
            self.log_lines.push(line);
            if self.log_lines.len() > 2000 {
                let cut = self.log_lines.len() - 2000;
                self.log_lines.drain(0..cut);
            }
        }
        // chat result (own channel, owns the busy flag)
        if let Some(rx) = &self.chat_rx {
            match rx.try_recv() {
                Ok(ChatMsg::Reply(text, secs)) => {
                    self.chat_busy = false;
                    self.chat_out = format!("{}\n\n— replied in {:.2}s", text, secs);
                    self.chat_rx = None;
                }
                Ok(ChatMsg::Err(e)) => {
                    self.chat_busy = false;
                    self.chat_out = format!("Error: {}", e);
                    self.chat_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.chat_busy = false;
                    self.chat_out = "Error: chat stopped.".to_string();
                    self.chat_rx = None;
                }
            }
        }
        // ready wait
        if let Some(rx) = &self.ready_rx {
            match rx.try_recv() {
                Ok(true) => {
                    self.server.status = "RUNNING".to_string();
                    // Refill model list for the status text; empty list is fine.
                    if let Ok(ids) = test_api(&self.settings) {
                        self.server.loaded_models = ids.clone();
                        self.server.status_text = format!(
                            "Server online. Models: {}",
                            if ids.is_empty() { "-".to_string() } else { ids.join(", ") }
                        );
                    }
                    self.ready_rx = None;
                }
                Ok(false) => {
                    self.server.status = "STOPPED".to_string();
                    self.server.status_text = "Startup timed out after 180s. Check Logs.".to_string();
                    self.ready_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.ready_rx = None;
                }
            }
        }
        self.server.poll_exit();
        // download progress
        if self.dl.running {
            if let Some(rx) = &self.dl_rx {
                while let Ok((done, total)) = rx.try_recv() {
                    self.dl.done = done;
                    self.dl.total = total;
                }
            }
            if let Some(rx) = &self.dl_done_rx {
                match rx.try_recv() {
                    Ok(Ok(tag)) => {
                        self.dl.running = false;
                        self.dl.label = format!("llama.cpp {} installed ✓ Pick a model, then Start.", tag);
                        self.dl.done = self.dl.total;
                        self.dl_rx = None;
                        self.dl_done_rx = None;
                        self.settings.engine = self.engine_dir().to_string_lossy().to_string();
                        self.settings.save();
                        self.toast(&format!("Engine installed ✓ ({})", tag));
                    }
                    Ok(Err(e)) => {
                        self.dl.running = false;
                        self.dl.label = format!("Failed: {}", e);
                        self.dl_rx = None;
                        self.dl_done_rx = None;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        if self.dl.running {
                            self.dl.running = false;
                            self.dl.label = "Download stopped.".to_string();
                            self.dl_rx = None;
                            self.dl_done_rx = None;
                        }
                    }
                }
            }
        }
    }

    fn do_chat(&mut self) {
        if self.chat_busy {
            return;
        }
        let prompt = self.chat_input.trim().to_string();
        if prompt.is_empty() {
            self.toast("Type a message first.");
            return;
        }
        self.chat_busy = true;
        self.chat_out = "Waiting for reply…".to_string();
        let settings = self.settings.clone();
        let (tx, rx) = mpsc::channel::<ChatMsg>();
        std::thread::spawn(move || {
            match chat(&settings, &prompt) {
                Ok((reply, secs)) => {
                    let _ = tx.send(ChatMsg::Reply(reply, secs));
                }
                Err(e) => {
                    let _ = tx.send(ChatMsg::Err(e));
                }
            }
        });
        self.chat_rx = Some(rx);
    }
}

fn load_icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let image = image::load_from_memory(ICON_PNG).ok()?;
    let image = image.to_rgba8();
    let (w, h) = (image.width() as usize, image.height() as usize);
    let pixels = image.into_raw();
    let color = egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels);
    Some(ctx.load_texture("llamaapp-icon", color, egui::TextureOptions::LINEAR))
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump_channels();
        if self.server.is_running() || self.dl.running || self.chat_busy || self.ready_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if self.last_tick.elapsed() > Duration::from_secs(1) {
            self.last_tick = Instant::now();
            ctx.request_repaint();
        }

        let starting = self.server.status == "STARTING";
        let running = self.server.is_running() || starting;

        // ----- sidebar -----
        egui::SidePanel::left("side")
            .default_width(236.0)
            .frame(egui::Frame::none().fill(COL_SIDE).stroke(egui::Stroke::new(1.0_f32, COL_LINE)).inner_margin(egui::Margin::same(10.0)))
            .show(ctx, |ui| {
                let avail_h = ui.available_height();
                let bottom_h = 132.0; // reserved: status + text + Start/Stop
                let nav_h = (avail_h - bottom_h).max(150.0);
                egui::ScrollArea::vertical().max_height(nav_h).auto_shrink([true, true]).show(ui, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.icon_tex {
                        ui.add(egui::Image::new((tex.id(), egui::vec2(40.0, 40.0))));
                    }
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("ModelDock").color(COL_TEXT).strong().size(20.0));
                        ui.label(egui::RichText::new("Control Center · llama.cpp").color(COL_DIM).size(11.5));
                    });
                });
                ui.add_space(8.0);
                ui.separator();

                let nav: [(&str, &[(Page, &str)]); 3] = [
                    ("RUN", &[(Page::Home, "⌂  Home"), (Page::Connect, "🔗  Connect"), (Page::Chat, "💬  Chat test")]),
                    ("SETUP", &[(Page::Engine, "⬇  llama.cpp engine"), (Page::Models, "📦  Models")]),
                    ("HELP", &[(Page::Logs, "≣  Logs")]),
                ];
                for (group, items) in nav {
                    ui.label(egui::RichText::new(group).color(COL_DIM).size(10.5).strong());
                    ui.add_space(3.0);
                    for &(page, label) in items {
                        let selected = self.page == page;
                        let fill = if selected { COL_SEL } else { egui::Color32::TRANSPARENT };
                        let txt_color = if selected { COL_ACCENT } else { COL_TEXT };
                        let btn = egui::Button::new(egui::RichText::new(label).color(txt_color).size(14.5))
                            .fill(fill)
                            .rounding(egui::Rounding::same(10.0))
                            .min_size(egui::vec2(200.0, 34.0));
                        if ui.add(btn).clicked() {
                            self.page = page;
                        }
                    }
                    ui.add_space(8.0);
                }
                if ui.add(egui::Button::new(egui::RichText::new("⚙  Settings…").color(COL_TEXT).size(14.0)).fill(egui::Color32::TRANSPARENT).rounding(egui::Rounding::same(10.0)).min_size(egui::vec2(200.0, 34.0))).clicked() {
                    self.edit = Some(EditState::from_settings(&self.settings, &self.profiles));
                    self.show_settings = true;
                }

                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let dot = if running { COL_GREEN } else if self.server.status == "ERROR" { COL_ERR } else { egui::Color32::from_rgb(0x64, 0x74, 0x8b) };
                        ui.label(egui::RichText::new("●").color(dot).size(15.0));
                        ui.label(egui::RichText::new(self.server.status.clone()).color(COL_TEXT).strong().size(13.0));
                        let up = self.server.uptime_text();
                        if !up.is_empty() {
                            ui.label(egui::RichText::new(format!("· up {}", up)).color(COL_DIM).size(12.0));
                        }
                    });
                    ui.label(egui::RichText::new(self.server.status_text.clone()).color(COL_DIM).size(11.5));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!running, strong_btn("▶ Start", "go")).clicked() {
                            self.start_server();
                        }
                        if ui.add_enabled(running, strong_btn("■ Stop", "stop")).clicked() {
                            self.stop_server();
                        }
                    });
                });
            });

        // ----- main -----
        egui::CentralPanel::default().frame(egui::Frame::none().fill(COL_BG).inner_margin(egui::Margin::same(18.0))).show(ctx, |ui| {
            let (title, sub) = match self.page {
                Page::Home => ("Home", "Start the server. Then copy the 4 values into your tool."),
                Page::Connect => ("Connect", "4 values for any IDE or tool. Copy and paste."),
                Page::Chat => ("Chat test", "One message to the running server."),
                Page::Engine => ("Setup — llama.cpp engine", "The engine runs your models. Set its folder here."),
                Page::Models => ("Setup — Models", "Your .gguf model files. Pick the folder here."),
                Page::Logs => ("Logs", "Server output, live."),
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).color(COL_TEXT).strong().size(24.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let pill = if starting {
                        egui::RichText::new("◌ starting… wait").color(COL_AMBER).strong().size(12.5)
                    } else if running {
                        egui::RichText::new("● running — paste now").color(COL_ACCENT).strong().size(12.5)
                    } else if self.server.status == "ERROR" {
                        egui::RichText::new("✗ error — see Logs").color(COL_ERR).strong().size(12.5)
                    } else {
                        egui::RichText::new("● server stopped").color(COL_DIM).strong().size(12.5)
                    };
                    ui.label(pill);
                });
            });
            ui.label(egui::RichText::new(sub).color(COL_DIM).size(13.0));
            ui.separator();
            ui.add_space(4.0);

            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.page {
                    Page::Home => self.page_home(ui),
                    Page::Connect => self.page_connect(ui),
                    Page::Chat => self.page_chat(ui),
                    Page::Engine => self.page_engine(ui),
                    Page::Models => self.page_models(ui),
                    Page::Logs => self.page_logs(ui),
                }
            });
        });

        // ----- dialogs -----
        if self.show_guide {
            self.guide_window(ctx);
        }
        if self.show_settings {
            self.settings_window(ctx);
        }
        if let Some(c) = self.confirm.clone() {
            let mut act = false;
            let mut cancel = false;
            egui::Window::new(&c.title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.set_min_width(420.0);
                    ui.label(egui::RichText::new(c.body.as_str()).color(COL_TEXT).size(14.0));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add(strong_btn("Yes, download", "go")).clicked() {
                            act = true;
                        }
                        if ui.add(std_btn("Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
            if act {
                self.confirm = None;
                if c.action == ConfirmAction::DownloadEngine {
                    self.start_download();
                }
            }
            if cancel {
                self.confirm = None;
            }
        }
        if let Some((msg, at)) = self.toast.clone() {
            if at.elapsed() < Duration::from_secs(4) {
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -18.0))
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style())
                            .fill(COL_PANEL)
                            .stroke(egui::Stroke::new(1.0_f32, COL_LINE))
                            .rounding(egui::Rounding::same(10.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(msg).color(COL_TEXT).size(13.0));
                            });
                    });
            } else {
                self.toast = None;
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.server.stop();
    }
}

impl App {
    fn page_home(&mut self, ui: &mut egui::Ui) {
        if !self.engine_installed() {
            let expected = self.exe_path().display().to_string();
            let mut go_engine = false;
            card(ui, "⬇ llama.cpp engine", "Shown only when the engine is missing. Open Setup to download it, or read the guide.", |ui| {
                ui.label(egui::RichText::new(format!(
                    "No engine yet. Expected: {}\nOpen Setup — llama.cpp engine. Press Download engine there, or use the Manual guide.",
                    expected
                )).color(COL_DIM).size(13.0));
                if ui.add(strong_btn("Open Setup — llama.cpp engine →", "go")).clicked() {
                    go_engine = true;
                }
            });
            if go_engine {
                self.page = Page::Engine;
            }
        }

        let mut do_start = false;
        let mut do_stop = false;
        let mut do_test = false;
        card(ui, "Server", "One button starts llama-server with your model. One button stops it.", |ui| {
        let running = self.server.is_running() || self.server.status == "STARTING";
        let status_word = match self.server.status.as_str() {
            "RUNNING" => "Running",
            "STARTING" => "Starting",
            "ERROR" => "Error",
            _ => "Stopped",
        };
        let status_color = match self.server.status.as_str() {
            "RUNNING" => COL_ACCENT,
            "STARTING" => COL_AMBER,
            "ERROR" => COL_ERR,
            _ => COL_TEXT,
        };
        ui.label(egui::RichText::new(status_word).color(status_color).strong().size(30.0));
        ui.horizontal(|ui| {
            if ui.add_enabled(!running, strong_btn("▶ Start server", "go")).clicked() {
                do_start = true;
            }
            if ui.add_enabled(running, strong_btn("■ Stop", "stop")).clicked() {
                do_stop = true;
            }
            if ui.add(std_btn("Test API")).clicked() {
                do_test = true;
            }
        });
        ui.label(egui::RichText::new(self.server.status_text.clone()).color(COL_DIM).size(13.0));
        });
        if do_start {
            self.start_server();
        }
        if do_stop {
            self.stop_server();
        }
        if do_test {
            match test_api(&self.settings) {
                Ok(ids) => {
                    let m = if ids.is_empty() { "connected".to_string() } else { ids.join(", ") };
                    self.toast(&format!("API OK — {}", m));
                    self.log(&format!("[app] test api ok: {}", m));
                }
                Err(e) => self.toast(&format!("Test failed: {}", e)),
            }
        }

        let mut do_rescan_home = false;
        let mut picked_home_model: Option<String> = None;
        card(ui, "Model", "Pick the .gguf file. It starts when you press Start.", |ui| {
        ui.label(egui::RichText::new("Model file").color(COL_DIM).size(12.0));
        let models = self.models();
        let mut names: Vec<String> = models.iter().map(|m| m.name.clone()).collect();
        if names.is_empty() {
            names.push("No .gguf files found".to_string());
        }
        let mut chosen = self.settings.model.clone();
        if !names.contains(&chosen) {
            chosen = names.first().cloned().unwrap_or_default();
        }
        egui::ComboBox::from_id_salt("home_model")
            .selected_text(if models.is_empty() { "No .gguf files found" } else { chosen.as_str() })
            .width(520.0)
            .show_ui(ui, |ui| {
                for n in &names {
                    if ui.selectable_value(&mut chosen, n.clone(), n.clone()).clicked() {
                        picked_home_model = Some(n.clone());
                    }
                }
            });
        let meta = models.iter().find(|m| m.name == self.settings.model);
        if let Some(m) = meta {
            ui.label(egui::RichText::new(format!("{} · {} · {} model(s)", m.name, fmt_size(m.size_bytes), models.len())).color(COL_DIM).size(12.5));
        } else if models.is_empty() {
            ui.label(egui::RichText::new("No models yet. Open Setup — Models and set the models folder.").color(COL_DIM).size(12.5));
        }
        let warns = self.warnings();
        if !warns.is_empty() {
            ui.label(egui::RichText::new(warns.join("   ·   ")).color(COL_AMBER).size(12.5));
        }
        ui.add_space(6.0);
        if ui.add(std_btn("↻ Rescan")).clicked() {
            do_rescan_home = true;
        }
        });
        if let Some(name) = picked_home_model {
            self.settings.model = name;
            self.settings.save();
        }
        if do_rescan_home {
            self.refresh_models();
        }
        card(ui, "Connection", "Same 4 values as the Connect tab.", |ui| {
        let c = connection(&self.settings);
        let shown_key = if self.reveal_key { c.key.clone() } else { "•".repeat(c.key.chars().count().min(24)) };
        ui.horizontal(|ui| {
            if ui.add(std_btn(if self.reveal_key { "Hide key" } else { "Show key" })).clicked() {
                self.reveal_key = !self.reveal_key;
            }
            if ui.add(std_btn("Open Connect page →")).clicked() {
                self.page = Page::Connect;
            }
        });
        ui.label(egui::RichText::new(format!("{}  ·  model {}  ·  key {}  ·  {} tokens", c.url, c.model, shown_key, thousands(c.ctx))).color(COL_DIM).size(13.0));
        });
    }

    fn page_connect(&mut self, ui: &mut egui::Ui) {
        let mut copied: Option<String> = None;
        card(ui, "🔗 Copy these 4 values — paste into your tool",
             "Works with VS Code, Antigravity, Claude Code, Zed and Freebuff. Paste the 4 values — no config file is needed.", |ui| {
        let c = connection(&self.settings);
        let shown_key = if self.reveal_api { c.key.clone() } else { "•".repeat(c.key.chars().count().min(24)) };
        let ctx_text = format!("{} tokens", thousands(c.ctx));
        let fields: Vec<(&str, &str, String, String)> = vec![
            ("url", "API URL (Base URL)", c.url.clone(), c.url.clone()),
            ("key", "API Key", shown_key.clone(), c.key.clone()),
            ("model", "Model ID", c.model.clone(), c.model.clone()),
            ("ctx", "Context window", ctx_text.clone(), c.ctx.to_string()),
        ];
        for (key, label, value, _real) in &fields {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(*label).color(COL_DIM).size(12.0));
            ui.horizontal(|ui| {
                value_box(ui, value);
                if ui.add(std_btn("Copy")).clicked() {
                    let real = match *key {
                        "url" => c.url.clone(),
                        "key" => c.key.clone(),
                        "model" => c.model.clone(),
                        _ => c.ctx.to_string(),
                    };
                    copy_to_clipboard(ui, &real);
                    copied = Some(format!("Copied {}", label));
                }
            });
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.add(strong_btn("📋 Copy all 4", "go")).clicked() {
                let block = format!("API URL (Base URL): {}\nAPI Key: {}\nModel ID: {}\nContext window: {} tokens", c.url.clone(), c.key.clone(), c.model.clone(), thousands(c.ctx));
                copy_to_clipboard(ui, &block);
                copied = Some("Copied all 4 values ✓".to_string());
            }
            if ui.add(std_btn("Copy .env")).clicked() {
                let env = format!("OPENAI_BASE_URL={}\nOPENAI_API_KEY={}\nOPENAI_MODEL={}\nLLM_CONTEXT={}", c.url.clone(), c.key.clone(), c.model.clone(), c.ctx);
                copy_to_clipboard(ui, &env);
                copied = Some("Copied .env values ✓".to_string());
            }
            if ui.add(std_btn("Test API")).clicked() {
                copied = Some(match test_api(&self.settings) {
                    Ok(ids) => format!("API OK — {}", if ids.is_empty() { "connected".to_string() } else { ids.join(", ") }),
                    Err(e) => format!("Test failed: {}", e),
                });
            }
            if ui.add(std_btn("llama Web UI ↗")).clicked() {
                let base = c.url.trim_end_matches("/v1").to_string();
                let _ = open::that(base);
            }
        });
        ui.add_space(6.0);
        ui.checkbox(&mut self.reveal_api, egui::RichText::new("Show API key").color(COL_TEXT).size(13.0));
        ui.label(egui::RichText::new("Tip: start the server on Home first, then paste these into your IDE.").color(COL_DIM).size(12.5));
        });
        if let Some(m) = copied {
            self.toast(&m);
        }
    }

    fn page_chat(&mut self, ui: &mut egui::Ui) {
        let mut send_now = false;
        card(ui, "💬 Chat test", "Sends one message to the running server. Start the server on Home first.", |ui| {
        let mut send_clicked = false;
        ui.horizontal(|ui| {
            let resp = ui.add(egui::TextEdit::singleline(&mut self.chat_input)
                .hint_text("Type a message, press Enter or Send")
                .desired_width(480.0)
                .font(egui::FontId::new(15.0, egui::FontFamily::Proportional)));
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let send = ui.add_enabled(!self.chat_busy, strong_btn(if self.chat_busy { "Sending…" } else { "Send" }, "go")).clicked();
            if enter || send {
                send_clicked = true;
                send_now = true;
            }
        });
        // (sendNow applied after card closes below)
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Reply").color(COL_TEXT).strong().size(15.0));
        egui::Frame::none()
            .fill(COL_INSET)
            .stroke(egui::Stroke::new(1.0_f32, COL_LINE))
            .rounding(egui::Rounding::same(10.0))
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_height(180.0);
                ui.set_width(640.0);
                ui.label(egui::RichText::new(self.chat_out.clone()).color(COL_TEXT).size(14.0));
            });
        if self.chat_busy {
            ui.spinner();
        }
        });
        if send_now {
            self.do_chat();
        }
    }

    fn page_engine(&mut self, ui: &mut egui::Ui) {
        let mut browse_engine = false;
        let mut open_engine = false;
        card(ui, "⬇ llama.cpp engine", "This is the program that runs your models. It must sit in the engine folder below.", |ui| {
        ui.label(egui::RichText::new("Engine folder").color(COL_DIM).size(12.0));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.settings.engine).desired_width(ui.available_width() - 190.0).font(egui::TextStyle::Monospace));
            if ui.add(std_btn("Browse…")).clicked() {
                browse_engine = true;
            }
            if ui.add(std_btn("Open folder ↗")).clicked() {
                open_engine = true;
            }
        });
        if self.engine_installed() {
            ui.label(egui::RichText::new("✓ Engine installed").color(COL_ACCENT).strong().size(15.0));
            ui.label(egui::RichText::new(format!("Found: {}", self.exe_path().display())).color(COL_DIM).size(13.0));
        } else {
            ui.label(egui::RichText::new("✗ Engine not found yet").color(COL_AMBER).strong().size(15.0));
            ui.label(egui::RichText::new(format!("Expected: {}\nPut llama-server.exe in the folder above, or use Browse to point at your install.", self.exe_path().display())).color(COL_DIM).size(13.0));
        }
        });
        if browse_engine {
            if let Some(picked) = rfd::FileDialog::new().set_directory(self.engine_dir()).pick_folder() {
                self.settings.engine = picked.to_string_lossy().to_string();
                self.settings.save();
            }
        }
        if open_engine {
            open_folder(&self.engine_dir());
        }

        let mut do_confirm = false;
        let mut do_guide = false;
        card(ui, "⬇ Download llama.cpp engine", "One click: find the latest Windows build, download it, unzip it above. Asks first.", |ui| {
        let pct = if self.dl.total > 0 { (self.dl.done as f64 / self.dl.total as f64 * 100.0) as u32 } else { 0 };
        ui.add(egui::ProgressBar::new(pct as f32 / 100.0).desired_width(640.0).show_percentage());
        let label = if self.dl.running && self.dl.total > 0 {
            format!("Downloading… {}%  ({} / {} MB)", pct, self.dl.done / 1048576, self.dl.total / 1048576)
        } else {
            self.dl.label.clone()
        };
        ui.label(egui::RichText::new(label).color(COL_DIM).size(13.0));
        ui.horizontal(|ui| {
            if self.engine_installed() {
                ui.label(egui::RichText::new("Engine already installed.").color(COL_DIM).size(13.0));
            } else if ui.add_enabled(!self.dl.running, strong_btn(if self.dl.running { "Downloading…" } else { "⬇ Download llama.cpp engine" }, "go")).clicked() {
                do_confirm = true;
            }
            if ui.add(std_btn("Manual guide (no download)")).clicked() {
                do_guide = true;
            }
        });
        ui.label(egui::RichText::new("Size is a few hundred MB. Resume works if the internet drops.").color(COL_DIM).size(12.0));
        });
        if do_confirm {
            self.confirm = Some(Confirm {
                title: "ModelDock".to_string(),
                body: "Download the latest llama.cpp engine?\n\nIt downloads the Windows build from GitHub, shows progress, and unzips it into your engine folder.\nSize: a few hundred MB. Continue?".to_string(),
                action: ConfirmAction::DownloadEngine,
            });
        }
        if do_guide {
            self.show_guide = true;
        }
    }

    fn page_models(&mut self, ui: &mut egui::Ui) {
        let mut browse_models = false;
        let mut open_models = false;
        let mut do_rescan_m = false;
        card(ui, "📦 Models folder", "Your .gguf files live here. The app reads this folder and shows every model in it.", |ui| {
        ui.label(egui::RichText::new("Models folder").color(COL_DIM).size(12.0));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.settings.models_folder).desired_width(ui.available_width() - 290.0).font(egui::TextStyle::Monospace));
            if ui.add(std_btn("Browse…")).clicked() {
                browse_models = true;
            }
            if ui.add(std_btn("Open folder ↗")).clicked() {
                open_models = true;
            }
            if ui.add(std_btn("↻ Rescan")).clicked() {
                do_rescan_m = true;
            }
        });
        let models = self.models();
        let total: u64 = models.iter().map(|m| m.size_bytes).sum();
        if models.is_empty() {
            ui.label(egui::RichText::new(format!("No .gguf files here yet · folder: {}", self.models_dir().display())).color(COL_DIM).size(13.0));
        } else {
            ui.label(egui::RichText::new(format!("{} model(s) · {} total · folder: {}", models.len(), fmt_size(total), self.models_dir().display())).color(COL_DIM).size(13.0));
        }
        });
        if browse_models {
            if let Some(picked) = rfd::FileDialog::new().set_directory(self.models_dir()).pick_folder() {
                self.settings.models_folder = picked.to_string_lossy().to_string();
                self.settings.save();
                self.refresh_models();
            }
        }
        if open_models {
            open_folder(&self.models_dir());
        }
        if do_rescan_m {
            self.refresh_models();
        }

        let models = self.models();
        let mut picked_model: Option<String> = None;
        card(ui, "Models in this folder", "", |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Model file").color(COL_DIM).size(12.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new("Size").color(COL_DIM).size(12.0).strong());
            });
        });
        for m in &models {
            let selected = m.name == self.settings.model;
            let txt = if selected { format!("▸ {}", m.name) } else { m.name.clone() };
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(egui::RichText::new(txt).color(if selected { COL_ACCENT } else { COL_TEXT }).monospace().size(13.5)).fill(egui::Color32::TRANSPARENT).rounding(egui::Rounding::same(8.0))).clicked() {
                    picked_model = Some(m.name.clone());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(fmt_size(m.size_bytes)).color(COL_DIM).monospace().size(13.0));
                });
            });
        }
        });
        if let Some(name) = picked_model {
            self.settings.model = name.clone();
            self.settings.save();
            self.toast(&format!("Selected: {}", name));
        }
        card(ui, "Get a model (later)", "A starter-model list with one-click download comes in a later step, only with your OK.", |ui| {
        ui.add_enabled(false, std_btn("Model download comes later"));
        });
    }

    fn page_logs(&mut self, ui: &mut egui::Ui) {
        let mut do_clear = false;
        let mut do_copy = false;
        card(ui, "≣ Live logs", "Server output as it happens. If Start fails, read the last red lines here.", |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.auto_scroll, egui::RichText::new("Auto-scroll").color(COL_TEXT).size(13.5));
            if ui.add(std_btn("Clear view")).clicked() {
                do_clear = true;
            }
            if ui.add(std_btn("Copy logs")).clicked() {
                do_copy = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(format!("{} lines", self.log_lines.len())).color(COL_DIM).size(12.0));
            });
        });
        let mut scroll = egui::ScrollArea::vertical().max_height(420.0);
        if self.auto_scroll {
            scroll = scroll.stick_to_bottom(true);
        }
        scroll.show(ui, |ui| {
            egui::Frame::none()
                .fill(COL_INSET)
                .stroke(egui::Stroke::new(1.0_f32, COL_LINE))
                .rounding(egui::Rounding::same(10.0))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    for line in &self.log_lines {
                        let color = if line.to_lowercase().contains("error") || line.contains("failed") {
                            COL_ERR
                        } else if line.contains("RUNNING") || line.contains("online") {
                            COL_ACCENT
                        } else {
                            COL_TEXT
                        };
                        ui.label(egui::RichText::new(line.clone()).color(color).monospace().size(12.5));
                    }
                    if self.log_lines.is_empty() {
                        ui.label(egui::RichText::new("Waiting for server output...  (start the server first)").color(COL_DIM).monospace().size(12.5));
                    }
                });
        });
        });
        if do_clear {
            self.log_lines.clear();
        }
        if do_copy {
            let text = self.log_lines.join("\n");
            let ctx2 = ui.ctx().clone();
            ctx2.copy_text(text);
            self.toast("Logs copied ✓");
        }
    }

    fn guide_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_guide;
        let mut close_clicked = false;
        egui::Window::new("Manual guide — install llama.cpp yourself")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(640.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Install llama.cpp by hand (5 steps)").color(COL_TEXT).strong().size(17.0));
                let steps = format!(
                    "1. Open this page in your browser:\n   https://github.com/ggml-org/llama.cpp/releases\n\n2. Open the newest release at the top.\n\n3. Download the file that ends with  -bin-win-cpu-x64.zip\n   (on an ARM PC: -bin-win-cpu-arm64.zip).\n\n4. Unzip it. Put every file inside the engine folder:\n   {}\n\n5. Come back here. Press Browse… if the folder differs, then Rescan Models and Start.\n\nTip: this app never downloads models. Models stay yours to choose.",
                    self.engine_dir().display()
                );
                egui::Frame::none()
                    .fill(COL_BTN)
                    .stroke(egui::Stroke::new(1.0_f32, COL_LINE))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_min_width(600.0);
                        ui.label(egui::RichText::new(steps).color(COL_TEXT).size(13.5));
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(strong_btn("Open releases page ↗", "go")).clicked() {
                        let _ = open::that("https://github.com/ggml-org/llama.cpp/releases");
                    }
                    if ui.add(std_btn("Open engine folder ↗")).clicked() {
                        open_folder(&self.engine_dir());
                    }
                    if ui.add(std_btn("Close")).clicked() {
                        close_clicked = true;
                    }
                });
            });
        if close_clicked {
            open = false;
        }
        if !open {
            self.show_guide = false;
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if self.edit.is_none() {
            self.edit = Some(EditState::from_settings(&self.settings, &self.profiles));
        }
        let mut open = self.show_settings;
        let mut save = false;
        let mut cancel = false;
        let mut test_result: Option<String> = None;
        egui::Window::new("Settings")
            .open(&mut open)
            .collapsible(false)
            .default_width(700.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let Some(e) = &mut self.edit else { return; };
                egui::ScrollArea::vertical().max_height(460.0).auto_shrink([false, false]).show(ui, |ui| {
                card(ui, "Folders", "Where the app finds the engine and your models.", |ui| {
                    folder_row(ui, "llama.cpp folder", &mut e.engine);
                    folder_row(ui, "GGUF models folder", &mut e.models_folder);
                });

                card(ui, "Runtime", "Port, context and speed. Restart the server after changes.", |ui| {
                    ui.horizontal(|ui| {
                        num_field(ui, "Port", &mut e.port);
                        num_field(ui, "Context (tokens)", &mut e.context);
                        num_field(ui, "Parallel slots", &mut e.parallel);
                    });
                    ui.horizontal(|ui| {
                        num_field(ui, "CPU threads (0=auto)", &mut e.threads);
                        num_field(ui, "GPU layers (0=CPU)", &mut e.gpu_layers);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Flash attention").color(COL_DIM).size(12.0));
                            combo_field(ui, &mut e.flash_attn, &["auto".to_string(), "on".to_string(), "off".to_string()]);
                        });
                    });
                });
                ui.horizontal(|ui| {
                    if ui.add(std_btn("Fast")).clicked() {
                        e.context = "8192".to_string();
                        e.parallel = "2".to_string();
                        e.threads = "0".to_string();
                        e.gpu_layers = "0".to_string();
                        e.flash_attn = "off".to_string();
                    }
                    if ui.add(std_btn("Balanced")).clicked() {
                        e.context = "16384".to_string();
                        e.parallel = "1".to_string();
                        e.gpu_layers = "0".to_string();
                        e.flash_attn = "auto".to_string();
                    }
                    if ui.add(std_btn("Max context")).clicked() {
                        e.context = "32768".to_string();
                        e.parallel = "1".to_string();
                        e.flash_attn = "on".to_string();
                    }
                });
                ui.add_space(10.0);

                card(ui, "Local API key", "The key your tools paste in Connect. Keep it secret.", |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut e.api_key)
                        .password(!self.reveal_api)
                        .desired_width(420.0)
                        .font(egui::TextStyle::Monospace));
                    if ui.add(std_btn(if self.reveal_api { "Hide" } else { "Show" })).clicked() {
                        self.reveal_api = !self.reveal_api;
                    }
                    if ui.add(std_btn("New")).clicked() {
                        e.api_key = rand_key();
                    }
                });
                ui.checkbox(&mut e.enforce_key, egui::RichText::new("Require this key on llama-server (--api-key)").color(COL_TEXT).size(13.5));
                });

                card(ui, "Connection mode", "Local runs llama-server. Remote uses an outside API.", |ui| {
                combo_field(ui, &mut e.mode, &["local".to_string(), "remote".to_string()]);
                if e.mode == "remote" {
                    ui.add_space(6.0);
                    text_field(ui, "Provider name", &mut e.remote_name, false);
                    text_field(ui, "Remote model ID", &mut e.remote_model, false);
                    text_field(ui, "Base URL", &mut e.remote_url, false);
                    text_field(ui, "Remote API key", &mut e.remote_key, true);
                    ui.horizontal(|ui| {
                        num_field(ui, "Max context", &mut e.remote_context);
                        num_field(ui, "Max output", &mut e.remote_output);
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Profile").color(COL_DIM).size(12.0));
                        ui.add(egui::TextEdit::singleline(&mut e.profile_name).desired_width(150.0).hint_text("name"));
                        let mut names: Vec<String> = self.profiles.keys().cloned().collect();
                        names.sort();
                        if names.is_empty() {
                            names.push("(no profiles)".to_string());
                        }
                        combo_field(ui, &mut e.profile_sel, &names);
                    });
                    ui.horizontal(|ui| {
                        if ui.add(std_btn("Save profile")).clicked() {
                            let name = if !e.profile_name.trim().is_empty() {
                                e.profile_name.trim().to_string()
                            } else {
                                e.remote_name.trim().to_string()
                            };
                            if !name.is_empty() {
                                self.profiles.insert(name.clone(), Profile {
                                    model: e.remote_model.clone(),
                                    url: e.remote_url.clone(),
                                    key: e.remote_key.clone(),
                                    context: e.remote_context.clone(),
                                    output: e.remote_output.clone(),
                                });
                                save_profiles(&self.profiles);
                                e.profile_name = name.clone();
                                test_result = Some(format!("Profile saved: {}", name));
                            }
                        }
                        if ui.add(std_btn("Load")).clicked() {
                            if let Some(p) = self.profiles.get(&e.profile_sel).cloned() {
                                e.remote_model = p.model;
                                e.remote_url = p.url;
                                e.remote_key = p.key;
                                e.remote_context = if p.context.is_empty() { "128000".to_string() } else { p.context };
                                e.remote_output = if p.output.is_empty() { "8192".to_string() } else { p.output };
                                e.remote_name = e.profile_sel.clone();
                                e.mode = "remote".to_string();
                            }
                        }
                        if ui.add(std_btn("Test remote")).clicked() {
                            let mut tmp = self.settings.clone();
                            e.apply_to(&mut tmp);
                            test_result = Some(match test_remote(&tmp) {
                                Ok(d) => format!("Remote OK — {}", d),
                                Err(err) => format!("Remote failed: {}", err),
                            });
                        }
                    });
                }
                });
                });
                if let Some(r) = &test_result {
                    ui.label(egui::RichText::new(r).color(COL_DIM).size(12.5));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Restart the server after you change port, context, or key.").color(COL_DIM).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(strong_btn("Save", "go")).clicked() {
                            save = true;
                        }
                        if ui.add(std_btn("Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        if !open {
            self.show_settings = false;
            self.edit = None;
        }
        if save {
            // Borrow note: `edit` is only read here, settings only written here.
            if let Some(e) = self.edit.clone() {
                e.apply_to(&mut self.settings);
                if self.settings.engine.trim().is_empty() {
                    self.settings.engine = default_engine_dir().to_string_lossy().to_string();
                }
                if self.settings.models_folder.trim().is_empty() {
                    self.settings.models_folder = default_models_dir().to_string_lossy().to_string();
                }
                self.settings.save();
                let _ = std::fs::create_dir_all(self.engine_dir());
                let _ = std::fs::create_dir_all(self.models_dir());
                self.refresh_models();
            }
            self.show_settings = false;
            self.edit = None;
        }
        if cancel {
            self.show_settings = false;
            self.edit = None;
        }
    }
}

fn window_icon() -> Option<egui::IconData> {
    let image = image::load_from_memory(ICON_PNG).ok()?;
    let image = image.resize_exact(256, 256, image::imageops::FilterType::Lanczos3).to_rgba8();
    let (w, h) = (image.width(), image.height());
    Some(egui::IconData {
        rgba: image.into_raw(),
        width: w,
        height: h,
    })
}

fn screen_work_size() -> (f32, f32) {
    #[cfg(windows)]
    {
        // SystemParametersInfo: SPI_GETWORKAREA = 0x0030 (taskbar kata hua hissa)
        #[repr(C)]
        struct RECT { left: i32, top: i32, right: i32, bottom: i32 }
        extern "system" {
            fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut std::ffi::c_void, f_win_ini: u32) -> i32;
        }
        unsafe {
            let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let ok = SystemParametersInfoW(0x0030, 0, &mut rect as *mut _ as *mut std::ffi::c_void, 0);
            if ok != 0 && rect.right > rect.left && rect.bottom > rect.top {
                return ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32);
            }
        }
    }
    (1920.0, 1040.0)
}

fn main() -> eframe::Result<()> {
    let (sw, sh) = screen_work_size();
    let inner_w = 1060.0_f32.min((sw - 60.0).max(820.0));
    let inner_h = 760.0_f32.min((sh - 60.0).max(620.0));
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([inner_w, inner_h])
        .with_min_inner_size([820.0, 620.0])
        .with_position([30.0, 30.0])
        .with_title("ModelDock - Local AI Control Center");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "ModelDock - Local AI Control Center",
        options,
        Box::new(|cc| {
            install_theme(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    )
}
