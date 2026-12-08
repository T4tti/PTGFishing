use std::io::Cursor;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontFamily, RichText, Vec2};
use ltfishing_core::config::FACEBOOK_SUPPORT_URL;
use ltfishing_core::fsm::{FishingEngine, FishingStats, UiEvent};
use ltfishing_core::settings::{load_settings, save_settings, Settings};
use ltfishing_core::timer::format_online_time;
use ltfishing_win::backend::{SystemClock, WinEmulatorBackend};
use ltfishing_win::capture::{is_screen_capturable, lock_workstation, WinCapture};
use ltfishing_win::click::WinClicker;
use ltfishing_win::memory::ProcessHandle;
use ltfishing_win::process::{
    discover_emulators, find_emulator_entry, is_device_locked, resolve_headless_pid, EmuInventory,
};

use crate::boot;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ICON_BYTES: &[u8] = include_bytes!("../../../../src/assets/icons8-shark-lineal-color-96.ico");

const BG_PINK: Color32 = Color32::from_rgb(0xEF, 0xA7, 0xB5);
const BG_WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const BG_GREEN: Color32 = Color32::from_rgb(0xA8, 0xE4, 0x64);
const BG_BLUE: Color32 = Color32::from_rgb(0x60, 0xC4, 0xDC);
const BG_PURPLE: Color32 = Color32::from_rgb(0xE8, 0x94, 0xEC);
const BG_VVIP: Color32 = Color32::from_rgb(0xBD, 0xB9, 0xFE);
const BG_BIG: Color32 = Color32::from_rgb(0xFF, 0xD7, 0x00);
const FG_BLACK: Color32 = Color32::BLACK;

pub fn compute_shutdown_seconds(hours: &str, minutes: &str, seconds: &str) -> u64 {
    let h = hours.trim().parse::<u64>().unwrap_or(0);
    let m = minutes.trim().parse::<u64>().unwrap_or(0);
    let s = seconds.trim().parse::<u64>().unwrap_or(0);
    h.saturating_mul(3600)
        .saturating_add(m.saturating_mul(60))
        .saturating_add(s)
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
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            connection_info: "Đang chờ...".to_string(),
            fish_info: "Đang chờ...".to_string(),
            stats: FishingStats::default(),
            online_seconds: 0,
            fishing_active: false,
            busy: false,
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
}

fn load_window_icon() -> Option<egui::IconData> {
    let icon_dir = ico::IconDir::read(Cursor::new(ICON_BYTES)).ok()?;
    let entry = icon_dir
        .entries()
        .iter()
        .max_by_key(|e| (e.width(), e.height()))?;
    let image = entry.decode().ok()?;
    Some(egui::IconData {
        rgba: image.rgba_data().to_vec(),
        width: image.width(),
        height: image.height(),
    })
}

fn install_vietnamese_fonts(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\comic.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("win_ui".to_owned(), egui::FontData::from_owned(bytes));
            if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                list.insert(0, "win_ui".to_owned());
            }
            if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
                list.insert(0, "win_ui".to_owned());
            }
            ctx.set_fonts(fonts);
            break;
        }
    }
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
    shutdown_modal_open: bool,
    hour_input: String,
    minute_input: String,
    second_input: String,
    screen_locked: Arc<AtomicBool>,
}

impl LtFishingApp {
    fn new(ctx: &egui::Context, exe_dir: &Path) -> Self {
        install_vietnamese_fonts(ctx);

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
            shutdown_modal_open: false,
            hour_input: "0".to_string(),
            minute_input: "0".to_string(),
            second_input: "0".to_string(),
            screen_locked: Arc::new(AtomicBool::new(false)),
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
        self.backend = None;
        self.balo_addr = None;
        self.inventory = discover_emulators();
        self.selected_emu = self
            .inventory
            .named_windows
            .first()
            .map(|e| e.display_name.clone())
            .unwrap_or_default();
        self.state.connection_info = "Đang chờ...".to_string();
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
            self.state.connection_info = "Hãy mở giả lập LDPlayer/MEmu".to_string();
            return;
        }

        self.state.busy = true;
        self.state.connection_info = "Đang tìm game...".to_string();
        self.balo_addr = None;
        let emu_name = self.selected_emu.clone();
        let entry = find_emulator_entry(&self.inventory, &emu_name).cloned();
        let pid_opt = resolve_headless_pid(&self.inventory, &emu_name);
        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();

        thread::spawn(move || {
            let result = (|| -> Result<(u32, WinEmulatorBackend), String> {
                let pid = pid_opt.ok_or_else(|| {
                    format!("Không tìm thấy tiến trình Headless cho {emu_name}")
                })?;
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

    fn trigger_lock_screen(&self) {
        self.screen_locked.store(true, Ordering::Relaxed);
        let _ = lock_workstation();
        let flag = self.screen_locked.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(1));
            while flag.load(Ordering::Relaxed) {
                if is_device_locked() && !is_screen_capturable() {
                    flag.store(false, Ordering::Relaxed);
                    return;
                }
                if !is_device_locked() {
                    flag.store(false, Ordering::Relaxed);
                    return;
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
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
                    self.state.connection_info = format!("Đã tìm thấy game tại PID {pid}");
                    self.state.busy = false;
                }
                WorkerMsg::ConnectFailed(err) => {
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

    fn rarity_box(ui: &mut egui::Ui, bg: Color32, count: u32) {
        egui::Frame::none()
            .fill(bg)
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.set_min_width(48.0);
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new(count.to_string()).color(FG_BLACK).size(12.0));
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
            .fill(BG_PINK)
            .inner_margin(egui::Margin::same(16.0));

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                ui.visuals_mut().override_text_color = Some(FG_BLACK);

                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("CREATED BY LE TONG")
                            .size(22.0)
                            .strong()
                            .color(FG_BLACK),
                    );
                });
                ui.add_space(12.0);

                let controls_enabled = !self.state.busy && !self.state.fishing_active;
                let emu_names: Vec<String> = self
                    .inventory
                    .named_windows
                    .iter()
                    .map(|e| e.display_name.clone())
                    .collect();

                egui::Grid::new("controls_grid")
                    .num_columns(3)
                    .spacing([10.0, 10.0])
                    .show(ui, |ui| {
                        let btn_size = Vec2::new(120.0, 30.0);

                        if ui
                            .add_enabled(
                                controls_enabled,
                                egui::Button::new("Làm mới").min_size(btn_size),
                            )
                            .clicked()
                        {
                            self.refresh_emulators();
                        }

                        ui.add_enabled_ui(controls_enabled, |ui| {
                            egui::ComboBox::from_id_salt("emu_select")
                                .width(150.0)
                                .selected_text(if self.selected_emu.is_empty() {
                                    "Chọn giả lập"
                                } else {
                                    &self.selected_emu
                                })
                                .show_ui(ui, |ui| {
                                    for name in &emu_names {
                                        ui.selectable_value(
                                            &mut self.selected_emu,
                                            name.clone(),
                                            name,
                                        );
                                    }
                                });
                        });

                        if ui
                            .add_enabled(
                                controls_enabled,
                                egui::Button::new("Kết nối").min_size(btn_size),
                            )
                            .clicked()
                        {
                            self.start_connect(ctx);
                        }
                        ui.end_row();

                        if ui
                            .add_enabled(
                                controls_enabled,
                                egui::Button::new("Bắt đầu").min_size(btn_size),
                            )
                            .clicked()
                        {
                            self.start_fishing(ctx);
                        }

                        ui.label("");

                        if ui
                            .add(egui::Button::new("Tạm dừng").min_size(btn_size))
                            .clicked()
                        {
                            self.stop_fishing();
                        }
                        ui.end_row();

                        ui.label(
                            RichText::new("Vị trí cần")
                                .size(14.0)
                                .strong()
                                .color(FG_BLACK),
                        );
                        let prev_rod = self.rod_position;
                        egui::ComboBox::from_id_salt("rod_pos")
                            .width(150.0)
                            .selected_text(self.rod_position.to_string())
                            .show_ui(ui, |ui| {
                                for pos in 1..=18u8 {
                                    ui.selectable_value(
                                        &mut self.rod_position,
                                        pos,
                                        pos.to_string(),
                                    );
                                }
                            });
                        if self.rod_position != prev_rod {
                            self.persist_settings();
                        }
                        ui.label("");
                        ui.end_row();

                        if ui
                            .add(egui::Button::new("Đặt lại").min_size(btn_size))
                            .clicked()
                        {
                            self.state.reset_timer();
                        }

                        if ui
                            .add(egui::Button::new("Khóa máy").min_size(btn_size))
                            .clicked()
                        {
                            self.trigger_lock_screen();
                        }

                        if ui
                            .add_enabled(
                                !self.shutdown_modal_open,
                                egui::Button::new("Tắt máy").min_size(btn_size),
                            )
                            .clicked()
                        {
                            self.shutdown_modal_open = true;
                        }
                        ui.end_row();

                        if ui
                            .add(egui::Button::new("Báo lỗi").min_size(btn_size))
                            .clicked()
                        {
                            boot::open_url(FACEBOOK_SUPPORT_URL);
                        }
                        ui.end_row();
                    });

                ui.add_space(16.0);
                ui.label(
                    RichText::new(format_online_time(self.state.online_seconds))
                        .size(15.0)
                        .strong()
                        .color(FG_BLACK),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Thành công  {}", self.state.stats.success_count))
                            .size(14.0)
                            .strong()
                            .color(FG_BLACK),
                    );
                    ui.add_space(80.0);
                    ui.label(
                        RichText::new(format!("Thất bại  {}", self.state.stats.fail_count))
                            .size(14.0)
                            .strong()
                            .color(FG_BLACK),
                    );
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    Self::rarity_box(ui, BG_WHITE, self.state.stats.white_count);
                    Self::rarity_box(ui, BG_GREEN, self.state.stats.green_count);
                    Self::rarity_box(ui, BG_BLUE, self.state.stats.blue_count);
                    Self::rarity_box(ui, BG_PURPLE, self.state.stats.purple_count);
                    Self::rarity_box(ui, BG_VVIP, self.state.stats.vvip_count);
                    Self::rarity_box(ui, BG_BIG, self.state.stats.big_count);
                });

                ui.add_space(22.0);
                ui.label(
                    RichText::new(&self.state.connection_info)
                        .size(12.0)
                        .color(FG_BLACK),
                );
                ui.label(
                    RichText::new(&self.state.fish_info)
                        .size(12.0)
                        .color(FG_BLACK),
                );
            });

        if self.shutdown_modal_open {
            let mut open = true;
            egui::Window::new("Shutdown Option")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(290.0, 220.0))
                .frame(egui::Frame::window(&ctx.style()).fill(BG_PINK))
                .show(ctx, |ui| {
                    ui.visuals_mut().override_text_color = Some(FG_BLACK);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Tắt máy sau")
                                .size(18.0)
                                .strong()
                                .color(FG_BLACK),
                        );
                    });
                    ui.add_space(10.0);
                    egui::Grid::new("shutdown_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Giờ").size(15.0).strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.hour_input)
                                    .desired_width(110.0),
                            );
                            ui.end_row();
                            ui.label(RichText::new("Phút").size(15.0).strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.minute_input)
                                    .desired_width(110.0),
                            );
                            ui.end_row();
                            ui.label(RichText::new("Giây").size(15.0).strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.second_input)
                                    .desired_width(110.0),
                            );
                            ui.end_row();
                        });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.button("Xác nhận").clicked() {
                            let secs = compute_shutdown_seconds(
                                &self.hour_input,
                                &self.minute_input,
                                &self.second_input,
                            );
                            let _ = Command::new("shutdown")
                                .args(["-s", "-t", &secs.to_string()])
                                .creation_flags(CREATE_NO_WINDOW)
                                .spawn();
                        }
                        if ui.button("Xóa hẹn giờ").clicked() {
                            let _ = Command::new("shutdown")
                                .arg("-a")
                                .creation_flags(CREATE_NO_WINDOW)
                                .spawn();
                        }
                    });
                });
            if !open {
                self.shutdown_modal_open = false;
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.persist_settings();
    }
}

pub fn run_ui(exe_dir: PathBuf) -> Result<(), eframe::Error> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([470.0, 490.0])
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
    fn test_compute_shutdown_seconds() {
        assert_eq!(compute_shutdown_seconds("1", "2", "3"), 3723);
        assert_eq!(compute_shutdown_seconds("", "5", ""), 300);
        assert_eq!(compute_shutdown_seconds("abc", "-1", "10"), 10);
        assert_eq!(
            compute_shutdown_seconds("999999999999999999", "0", "0"),
            u64::MAX
        );
    }

    #[test]
    fn test_ui_state_applies_events_and_resets() {
        let mut st = UiState {
            connection_info: "Đang chờ...".into(),
            fish_info: "Đang chờ...".into(),
            fishing_active: true,
            busy: true,
            online_seconds: 120,
            ..Default::default()
        };

        st.apply_ui_event(UiEvent::ConnectionStatus(
            "Đã tìm thấy game tại PID 123".into(),
        ));
        assert_eq!(st.connection_info, "Đã tìm thấy game tại PID 123");

        st.apply_ui_event(UiEvent::FishStatus("Cá cắn".into()));
        assert_eq!(st.fish_info, "Cá cắn");

        let stats = FishingStats {
            success_count: 3,
            fail_count: 1,
            green_count: 2,
            big_count: 1,
            ..Default::default()
        };
        st.apply_ui_event(UiEvent::Stats(stats));
        assert_eq!(st.stats.success_count, 3);
        assert_eq!(st.stats.big_count, 1);

        st.apply_ui_event(UiEvent::Stopped);
        assert!(!st.fishing_active);
        assert!(!st.busy);

        st.reset_timer();
        assert_eq!(st.online_seconds, 0);
        assert_eq!(st.stats, FishingStats::default());
    }
}
