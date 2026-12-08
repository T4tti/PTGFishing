use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, ColorImage, FontFamily, Layout, RichText, Rounding, Stroke,
    TextureHandle, Vec2,
};
use ltfishing_core::config::VERSION;
use ltfishing_core::fsm::{FishingEngine, FishingStats, UiEvent};
use ltfishing_core::settings::{load_settings, save_settings, Settings};
use ltfishing_core::timer::format_online_time;
use ltfishing_win::backend::{SystemClock, WinEmulatorBackend};
use ltfishing_win::capture::WinCapture;
use ltfishing_win::click::WinClicker;
use ltfishing_win::memory::ProcessHandle;
use ltfishing_win::process::{
    discover_emulators, find_emulator_entry, resolve_headless_pid, EmuInventory,
};

const ICON_BYTES: &[u8] = include_bytes!("../../../../src/assets/icons8-shark-lineal-color-96.ico");

// Semantic dark dashboard palette (ui-ux-pro-max)
const BG_CANVAS: Color32 = Color32::from_rgb(0x0F, 0x12, 0x21);
const BG_CARD: Color32 = Color32::from_rgb(0x17, 0x1C, 0x30);
const BORDER_CARD: Color32 = Color32::from_rgb(0x28, 0x30, 0x4D);
const BG_ELEVATED: Color32 = Color32::from_rgb(0x1E, 0x25, 0x40);
const BORDER_ELEVATED: Color32 = Color32::from_rgb(0x33, 0x3E, 0x63);

const ACCENT_PRIMARY: Color32 = Color32::from_rgb(0x7C, 0x3A, 0xED);
const ACCENT_SUCCESS: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
const ACCENT_DANGER: Color32 = Color32::from_rgb(0xE1, 0x1D, 0x48);
const ACCENT_INFO: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);

const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
const TEXT_ON_SUCCESS: Color32 = Color32::from_rgb(0x04, 0x1E, 0x15);

// Rarity indicator accents (paired with Vietnamese labels)
const RARITY_WHITE: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);
const RARITY_GREEN: Color32 = Color32::from_rgb(0x4A, 0xDE, 0x80);
const RARITY_BLUE: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
const RARITY_PURPLE: Color32 = Color32::from_rgb(0xE8, 0x79, 0xF9);
const RARITY_VVIP: Color32 = Color32::from_rgb(0xA7, 0x8B, 0xFA);
const RARITY_BIG: Color32 = Color32::from_rgb(0xFA, 0xCC, 0x15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStatusBadge {
    Disconnected,
    Connecting,
    Ready,
    Running,
    Error,
}

pub fn compute_success_rate(success: u32, fail: u32) -> Option<f32> {
    let total = success.saturating_add(fail);
    if total == 0 {
        None
    } else {
        Some((success as f32) * 100.0 / (total as f32))
    }
}

pub enum WorkerMsg {
    Connected {
        emu_name: String,
        pid: u32,
        backend: Box<WinEmulatorBackend>,
    },
    ConnectFailed(String),
    Event(UiEvent),
    FishingFinished {
        backend: Option<Box<WinEmulatorBackend>>,
        balo_addr: Option<usize>,
    },
}

#[derive(Debug)]
pub struct UiState {
    pub connection_info: String,
    pub fish_info: String,
    pub stats: FishingStats,
    pub online_seconds: u64,
    pub fishing_active: bool,
    pub busy: bool,
    pub connection_error: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            connection_info: "Chưa kết nối giả lập".to_string(),
            fish_info: "Đang chờ...".to_string(),
            stats: FishingStats::default(),
            online_seconds: 0,
            fishing_active: false,
            busy: false,
            connection_error: false,
        }
    }
}

impl UiState {
    pub fn apply_ui_event(&mut self, event: UiEvent) {
        match event {
            UiEvent::ConnectionStatus(s) => self.connection_info = s,
            UiEvent::FishStatus(s) => self.fish_info = s,
            UiEvent::Stats(stats) => self.stats = stats,
            UiEvent::Stopped => {
                self.fishing_active = false;
                self.busy = false;
            }
        }
    }

    pub fn reset_timer(&mut self) {
        self.online_seconds = 0;
        self.stats = FishingStats::default();
    }

    pub fn status_badge(&self, has_backend: bool) -> AppStatusBadge {
        if self.fishing_active {
            AppStatusBadge::Running
        } else if self.busy {
            AppStatusBadge::Connecting
        } else if self.connection_error {
            AppStatusBadge::Error
        } else if has_backend {
            AppStatusBadge::Ready
        } else {
            AppStatusBadge::Disconnected
        }
    }
}

fn decode_shark_icon() -> Option<(u32, u32, Vec<u8>)> {
    let icon_dir = ico::IconDir::read(Cursor::new(ICON_BYTES)).ok()?;
    let entry = icon_dir
        .entries()
        .iter()
        .max_by_key(|e| (e.width(), e.height()))?;
    let image = entry.decode().ok()?;
    Some((image.width(), image.height(), image.rgba_data().to_vec()))
}

fn load_window_icon() -> Option<egui::IconData> {
    let (width, height, rgba) = decode_shark_icon()?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
}

fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let (w, h, rgba) = decode_shark_icon()?;
    let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture("ltfishing_logo", img, egui::TextureOptions::LINEAR))
}

fn configure_theme_and_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    for path in [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("win_sans".to_owned(), egui::FontData::from_owned(bytes));
            if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                list.insert(0, "win_sans".to_owned());
            }
            break;
        }
    }

    for path in [
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\CascadiaMono.ttf",
        r"C:\Windows\Fonts\lucon.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("win_mono".to_owned(), egui::FontData::from_owned(bytes));
            if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
                list.insert(0, "win_mono".to_owned());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_CANVAS;
    visuals.faint_bg_color = BG_ELEVATED;

    visuals.widgets.noninteractive.bg_fill = BG_ELEVATED;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_CARD);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_ELEVATED);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x28, 0x31, 0x54);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x28, 0x31, 0x54);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, RARITY_VVIP);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);

    visuals.widgets.active.bg_fill = Color32::from_rgb(0x31, 0x3D, 0x66);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x31, 0x3D, 0x66);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, ACCENT_PRIMARY);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.active.rounding = Rounding::same(8.0);

    visuals.selection.bg_fill = ACCENT_PRIMARY;
    visuals.selection.stroke = Stroke::new(1.5_f32, RARITY_VVIP);

    ctx.set_visuals(visuals);
}

struct LtFishingApp {
    settings_path: PathBuf,
    rod_position: u8,
    inventory: EmuInventory,
    selected_emu: String,
    backend: Option<Box<WinEmulatorBackend>>,
    balo_addr: Option<usize>,
    state: UiState,
    stop_flag: Arc<AtomicBool>,
    tx: mpsc::Sender<WorkerMsg>,
    rx: mpsc::Receiver<WorkerMsg>,
    last_timer_tick: Instant,
    logo_texture: Option<TextureHandle>,
}

impl LtFishingApp {
    fn new(ctx: &egui::Context, exe_dir: &Path) -> Self {
        configure_theme_and_fonts(ctx);
        let logo_texture = load_logo_texture(ctx);

        let settings_path = exe_dir.join("settings.json");
        let legacy_path = exe_dir.join("LETONG");
        let loaded = load_settings(&settings_path, Some(&legacy_path));
        let inventory = discover_emulators();
        let selected_emu = inventory
            .named_windows
            .first()
            .map(|e| e.display_name.clone())
            .unwrap_or_default();

        let (tx, rx) = mpsc::channel();
        Self {
            settings_path,
            rod_position: loaded.rod_position,
            inventory,
            selected_emu,
            backend: None,
            balo_addr: None,
            state: UiState::default(),
            stop_flag: Arc::new(AtomicBool::new(false)),
            tx,
            rx,
            last_timer_tick: Instant::now(),
            logo_texture,
        }
    }

    fn persist_settings(&self) {
        let _ = save_settings(
            &self.settings_path,
            &Settings {
                rod_position: self.rod_position,
            },
        );
    }

    fn refresh_emulators(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.state.fishing_active = false;
        self.state.busy = false;
        self.state.connection_error = false;
        self.backend = None;
        self.balo_addr = None;
        self.inventory = discover_emulators();
        self.selected_emu = self
            .inventory
            .named_windows
            .first()
            .map(|e| e.display_name.clone())
            .unwrap_or_default();
        self.state.connection_info = if self.selected_emu.is_empty() {
            "Chưa tìm thấy giả lập".to_string()
        } else {
            "Chưa kết nối giả lập".to_string()
        };
        self.state.fish_info = "Đang chờ...".to_string();
    }

    fn start_connect(&mut self, ctx: &egui::Context) {
        if self.state.busy || self.state.fishing_active {
            return;
        }
        if self.selected_emu.is_empty() {
            self.inventory = discover_emulators();
            if let Some(first) = self.inventory.named_windows.first() {
                self.selected_emu = first.display_name.clone();
            }
        }
        if self.selected_emu.is_empty() {
            self.state.connection_error = true;
            self.state.connection_info = "Hãy mở giả lập LDPlayer/MEmu".to_string();
            return;
        }

        self.state.busy = true;
        self.state.connection_error = false;
        self.state.connection_info = "Đang tìm game...".to_string();
        self.balo_addr = None;
        let emu_name = self.selected_emu.clone();
        let entry = find_emulator_entry(&self.inventory, &emu_name).cloned();
        let pid_opt = resolve_headless_pid(&self.inventory, &emu_name);
        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();

        thread::spawn(move || {
            let result = (|| -> Result<(u32, WinEmulatorBackend), String> {
                let pid = pid_opt
                    .ok_or_else(|| format!("Không tìm thấy tiến trình Headless cho {emu_name}"))?;
                let process = ProcessHandle::open_read(pid).map_err(|e| e.to_string())?;
                let capture =
                    WinCapture::new(entry.as_ref(), &emu_name).map_err(|e| e.to_string())?;
                let clicker =
                    WinClicker::new(entry.as_ref(), &emu_name).map_err(|e| e.to_string())?;
                Ok((
                    pid,
                    WinEmulatorBackend {
                        process,
                        capture,
                        clicker,
                    },
                ))
            })();

            match result {
                Ok((pid, backend)) => {
                    let _ = tx.send(WorkerMsg::Connected {
                        emu_name,
                        pid,
                        backend: Box::new(backend),
                    });
                }
                Err(_) => {
                    let _ = tx.send(WorkerMsg::ConnectFailed("Hãy mở game".to_string()));
                }
            }
            ctx_clone.request_repaint();
        });
    }

    fn start_fishing(&mut self, ctx: &egui::Context) {
        if self.state.busy || self.state.fishing_active {
            return;
        }
        let Some(mut backend) = self.backend.take() else {
            self.state.fish_info = "Bạn chưa chọn giả lập !".to_string();
            return;
        };

        self.state.busy = true;
        self.state.fishing_active = true;
        self.stop_flag.store(false, Ordering::Relaxed);
        self.last_timer_tick = Instant::now();

        let existing_balo = self.balo_addr;
        let rod_slot = self.rod_position;
        let initial_stats = self.state.stats;
        let stop_flag = self.stop_flag.clone();
        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();

        thread::spawn(move || {
            let clock = SystemClock;
            let mut engine = FishingEngine {
                stats: initial_stats,
            };

            let mut emit = |ev: UiEvent| {
                let _ = tx.send(WorkerMsg::Event(ev));
                ctx_clone.request_repaint();
            };

            let balo_addr = match existing_balo {
                Some(addr) => Some(addr),
                None => engine
                    .locate_balo(backend.as_mut(), &clock, rod_slot, &mut emit)
                    .ok(),
            };

            if let Some(addr) = balo_addr {
                engine.run_loop(backend.as_mut(), &clock, addr, &stop_flag, &mut emit);
            } else {
                emit(UiEvent::Stopped);
            }

            let _ = tx.send(WorkerMsg::FishingFinished {
                backend: Some(backend),
                balo_addr,
            });
            ctx_clone.request_repaint();
        });
    }

    fn stop_fishing(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.state.fishing_active = false;
        self.state.busy = false;
    }

    fn drain_worker_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Connected {
                    emu_name,
                    pid,
                    backend,
                } => {
                    self.selected_emu = emu_name;
                    self.backend = Some(backend);
                    self.state.connection_error = false;
                    self.state.connection_info = format!("Đã kết nối • PID {pid}");
                    self.state.busy = false;
                }
                WorkerMsg::ConnectFailed(err) => {
                    self.state.connection_error = true;
                    self.state.connection_info = err;
                    self.state.busy = false;
                }
                WorkerMsg::Event(ev) => {
                    self.state.apply_ui_event(ev);
                }
                WorkerMsg::FishingFinished { backend, balo_addr } => {
                    self.backend = backend;
                    self.balo_addr = balo_addr;
                    self.state.fishing_active = false;
                    self.state.busy = false;
                }
            }
        }
    }

    fn card_frame() -> egui::Frame {
        egui::Frame::none()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_CARD))
            .rounding(Rounding::same(12.0))
            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
    }

    fn section_title(ui: &mut egui::Ui, title: &str) {
        ui.label(RichText::new(title).size(11.0).strong().color(TEXT_MUTED));
        ui.add_space(6.0);
    }

    fn draw_dot(ui: &mut egui::Ui, color: Color32, radius: f32) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 2.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), radius, color);
    }

    fn render_header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(tex) = &self.logo_texture {
                ui.add(
                    egui::Image::new((tex.id(), Vec2::splat(30.0))).rounding(Rounding::same(7.0)),
                );
                ui.add_space(4.0);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new("LT Fishing")
                        .size(17.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(format!("v{VERSION} • Le Tong Auto Tool"))
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (label, dot_color) = match self.state.status_badge(self.backend.is_some()) {
                    AppStatusBadge::Running => ("Đang câu", ACCENT_SUCCESS),
                    AppStatusBadge::Connecting => ("Đang kết nối...", RARITY_BIG),
                    AppStatusBadge::Ready => ("Sẵn sàng", ACCENT_INFO),
                    AppStatusBadge::Error => ("Lỗi kết nối", ACCENT_DANGER),
                    AppStatusBadge::Disconnected => ("Chờ kết nối", TEXT_MUTED),
                };

                egui::Frame::none()
                    .fill(BG_ELEVATED)
                    .stroke(Stroke::new(1.0_f32, dot_color.gamma_multiply(0.5)))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                    .show(ui, |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            Self::draw_dot(ui, dot_color, 4.0);
                            ui.label(RichText::new(label).size(11.5).strong().color(TEXT_PRIMARY));
                        });
                    });
            });
        });
    }

    fn render_emulator_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let controls_enabled = !self.state.busy && !self.state.fishing_active;
        let emu_names: Vec<String> = self
            .inventory
            .named_windows
            .iter()
            .map(|e| e.display_name.clone())
            .collect();

        Self::card_frame().show(ui, |ui| {
            Self::section_title(ui, "THIẾT LẬP GIẢ LẬP");

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                ui.add_enabled_ui(controls_enabled, |ui| {
                    egui::ComboBox::from_id_salt("emu_select")
                        .width(214.0)
                        .selected_text(if self.selected_emu.is_empty() {
                            "Chưa tìm thấy giả lập"
                        } else {
                            &self.selected_emu
                        })
                        .show_ui(ui, |ui| {
                            for name in &emu_names {
                                ui.selectable_value(&mut self.selected_emu, name.clone(), name);
                            }
                        });
                });

                if ui
                    .add_enabled(
                        controls_enabled,
                        egui::Button::new(RichText::new("Làm mới").size(12.5))
                            .min_size(Vec2::new(74.0, 28.0)),
                    )
                    .clicked()
                {
                    self.refresh_emulators();
                }

                let connect_btn = egui::Button::new(
                    RichText::new("Kết nối")
                        .size(12.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                )
                .fill(ACCENT_PRIMARY)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(88.0, 28.0));

                if ui.add_enabled(controls_enabled, connect_btn).clicked() {
                    self.start_connect(ctx);
                }
            });

            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(RichText::new("Vị trí cần câu").size(12.5).color(TEXT_MUTED));
                let prev_rod = self.rod_position;
                egui::ComboBox::from_id_salt("rod_pos")
                    .width(64.0)
                    .selected_text(format!("Ô {}", self.rod_position))
                    .show_ui(ui, |ui| {
                        for pos in 1..=18u8 {
                            ui.selectable_value(&mut self.rod_position, pos, format!("Ô {pos}"));
                        }
                    });
                if self.rod_position != prev_rod {
                    self.persist_settings();
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let info_color = if self.state.connection_error {
                        ACCENT_DANGER
                    } else if self.backend.is_some() {
                        ACCENT_INFO
                    } else {
                        TEXT_MUTED
                    };
                    ui.label(
                        RichText::new(&self.state.connection_info)
                            .size(12.0)
                            .color(info_color),
                    );
                });
            });
        });
    }

    fn render_controls_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let can_start = !self.state.busy && !self.state.fishing_active;
        let can_stop = self.state.fishing_active;

        Self::card_frame().show(ui, |ui| {
            Self::section_title(ui, "ĐIỀU KHIỂN");

            ui.columns(2, |cols| {
                let start_fill = if can_start {
                    ACCENT_SUCCESS
                } else {
                    ACCENT_SUCCESS.gamma_multiply(0.35)
                };
                let start_text = if can_start {
                    TEXT_ON_SUCCESS
                } else {
                    TEXT_MUTED
                };
                let start_btn = egui::Button::new(
                    RichText::new("Bắt đầu câu")
                        .size(14.0)
                        .strong()
                        .color(start_text),
                )
                .fill(start_fill)
                .stroke(Stroke::NONE);
                let start_clicked = cols[0]
                    .add_enabled_ui(can_start, |ui| {
                        ui.add_sized(Vec2::new(ui.available_width(), 38.0), start_btn)
                    })
                    .inner
                    .clicked();
                if start_clicked {
                    self.start_fishing(ctx);
                }

                let stop_fill = if can_stop { ACCENT_DANGER } else { BG_ELEVATED };
                let stop_text = if can_stop { TEXT_PRIMARY } else { TEXT_MUTED };
                let stop_stroke = if can_stop {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0_f32, BORDER_ELEVATED)
                };
                let stop_btn = egui::Button::new(
                    RichText::new("Tạm dừng")
                        .size(14.0)
                        .strong()
                        .color(stop_text),
                )
                .fill(stop_fill)
                .stroke(stop_stroke);
                let stop_clicked = cols[1]
                    .add_enabled_ui(can_stop, |ui| {
                        ui.add_sized(Vec2::new(ui.available_width(), 38.0), stop_btn)
                    })
                    .inner
                    .clicked();
                if stop_clicked {
                    self.stop_fishing();
                }
            });

            ui.add_space(10.0);

            egui::Frame::none()
                .fill(BG_ELEVATED)
                .stroke(Stroke::new(1.0_f32, BORDER_ELEVATED))
                .rounding(Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let dot_color = if self.state.fishing_active {
                            ACCENT_SUCCESS
                        } else {
                            TEXT_MUTED
                        };
                        Self::draw_dot(ui, dot_color, 3.5);
                        ui.label(RichText::new("Trạng thái:").size(12.0).color(TEXT_MUTED));
                        ui.label(
                            RichText::new(&self.state.fish_info)
                                .size(12.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                    });
                });
        });
    }

    fn rarity_tile(ui: &mut egui::Ui, label: &str, accent: Color32, count: u32) {
        egui::Frame::none()
            .fill(BG_ELEVATED)
            .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.4)))
            .rounding(Rounding::same(8.0))
            .inner_margin(egui::Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    Self::draw_dot(ui, accent, 4.0);
                    ui.label(RichText::new(label).size(11.5).color(TEXT_MUTED));
                });
                ui.add_space(2.0);
                ui.label(
                    RichText::new(count.to_string())
                        .family(FontFamily::Monospace)
                        .size(16.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
            });
    }

    fn render_stats_card(&mut self, ui: &mut egui::Ui) {
        Self::card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                Self::section_title(ui, "THỐNG KÊ PHIÊN");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Đặt lại").size(11.5).color(TEXT_MUTED),
                            )
                            .fill(BG_ELEVATED)
                            .min_size(Vec2::new(64.0, 22.0)),
                        )
                        .clicked()
                    {
                        self.state.reset_timer();
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format_online_time(self.state.online_seconds))
                        .family(FontFamily::Monospace)
                        .size(22.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(rate) = compute_success_rate(
                        self.state.stats.success_count,
                        self.state.stats.fail_count,
                    ) {
                        ui.label(
                            RichText::new(format!("{rate:.0}%"))
                                .family(FontFamily::Monospace)
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                    }

                    ui.label(
                        RichText::new(format!("Thất bại {}", self.state.stats.fail_count))
                            .family(FontFamily::Monospace)
                            .size(12.5)
                            .strong()
                            .color(ACCENT_DANGER),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!("Thành công {}", self.state.stats.success_count))
                            .family(FontFamily::Monospace)
                            .size(12.5)
                            .strong()
                            .color(ACCENT_SUCCESS),
                    );
                });
            });

            ui.add_space(10.0);

            ui.columns(3, |cols| {
                Self::rarity_tile(
                    &mut cols[0],
                    "Trắng",
                    RARITY_WHITE,
                    self.state.stats.white_count,
                );
                Self::rarity_tile(
                    &mut cols[1],
                    "Xanh lá",
                    RARITY_GREEN,
                    self.state.stats.green_count,
                );
                Self::rarity_tile(
                    &mut cols[2],
                    "Xanh dương",
                    RARITY_BLUE,
                    self.state.stats.blue_count,
                );
            });
            ui.add_space(8.0);
            ui.columns(3, |cols| {
                Self::rarity_tile(
                    &mut cols[0],
                    "Tím",
                    RARITY_PURPLE,
                    self.state.stats.purple_count,
                );
                Self::rarity_tile(
                    &mut cols[1],
                    "VVIP",
                    RARITY_VVIP,
                    self.state.stats.vvip_count,
                );
                Self::rarity_tile(
                    &mut cols[2],
                    "Cá to",
                    RARITY_BIG,
                    self.state.stats.big_count,
                );
            });
        });
    }
}

impl eframe::App for LtFishingApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_messages();

        if self.state.fishing_active {
            if self.last_timer_tick.elapsed() >= Duration::from_secs(1) {
                self.state.online_seconds += 1;
                self.last_timer_tick = Instant::now();
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        let panel_frame = egui::Frame::none()
            .fill(BG_CANVAS)
            .inner_margin(egui::Margin::same(14.0));

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                self.render_header(ui);
                ui.add_space(12.0);
                self.render_emulator_card(ui, ctx);
                ui.add_space(10.0);
                self.render_controls_card(ui, ctx);
                ui.add_space(10.0);
                self.render_stats_card(ui);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.persist_settings();
    }
}

pub fn run_ui(exe_dir: PathBuf) -> Result<(), eframe::Error> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([460.0, 565.0])
        .with_resizable(false)
        .with_maximize_button(false);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "LT Fishing",
        options,
        Box::new(move |cc| Ok(Box::new(LtFishingApp::new(&cc.egui_ctx, &exe_dir)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_success_rate() {
        assert_eq!(compute_success_rate(0, 0), None);
        assert_eq!(compute_success_rate(3, 1), Some(75.0));
        assert_eq!(compute_success_rate(5, 0), Some(100.0));
    }

    #[test]
    fn test_ui_state_applies_events_and_status_badges() {
        let mut st = UiState::default();
        assert_eq!(st.status_badge(false), AppStatusBadge::Disconnected);

        st.busy = true;
        assert_eq!(st.status_badge(false), AppStatusBadge::Connecting);

        st.busy = false;
        assert_eq!(st.status_badge(true), AppStatusBadge::Ready);

        st.fishing_active = true;
        assert_eq!(st.status_badge(true), AppStatusBadge::Running);

        st.apply_ui_event(UiEvent::ConnectionStatus(
            "Đã tìm thấy game tại PID 123".into(),
        ));
        assert_eq!(st.connection_info, "Đã tìm thấy game tại PID 123");

        st.apply_ui_event(UiEvent::FishStatus("Cá cắn".into()));
        assert_eq!(st.fish_info, "Cá cắn");

        st.apply_ui_event(UiEvent::Stats(FishingStats {
            success_count: 3,
            fail_count: 1,
            green_count: 2,
            big_count: 1,
            ..Default::default()
        }));
        assert_eq!(st.stats.success_count, 3);
        assert_eq!(st.stats.big_count, 1);

        st.apply_ui_event(UiEvent::Stopped);
        assert!(!st.fishing_active);
        assert!(!st.busy);
        assert_eq!(st.status_badge(true), AppStatusBadge::Ready);

        st.connection_error = true;
        assert_eq!(st.status_badge(false), AppStatusBadge::Error);

        st.online_seconds = 120;
        st.reset_timer();
        assert_eq!(st.online_seconds, 0);
        assert_eq!(st.stats, FishingStats::default());
    }
}
