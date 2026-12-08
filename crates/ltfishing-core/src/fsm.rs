use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::coords::ClickAction;
use crate::vision::{BgrFrame, FishClassification, FishRarity};

pub const OFFSET_FISH_STATE: usize = 324;
pub const OFFSET_ROD: usize = 549;

pub const DELAY: Duration = Duration::from_millis(300);
pub const DELAY_LONGER: Duration = Duration::from_millis(600);
pub const POLL_INTERVAL: Duration = Duration::from_millis(40);
pub const STORE_TIMEOUT: Duration = Duration::from_secs(5);
pub const STATE_20_WAIT: Duration = Duration::from_secs(5);

pub trait EmulatorBackend {
    fn capture_frame(&mut self) -> Result<BgrFrame, String>;
    fn click(&mut self, action: ClickAction) -> Result<(), String>;
    fn scan_balo_candidates(&mut self) -> Result<Vec<usize>, String>;
    fn read_i32(&self, addr: usize) -> Result<i32, String>;
}

pub trait Clock {
    fn sleep(&self, dur: Duration);
    fn now(&self) -> Instant;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FishingStats {
    pub success_count: u32,
    pub fail_count: u32,
    pub white_count: u32,
    pub green_count: u32,
    pub blue_count: u32,
    pub purple_count: u32,
    pub vvip_count: u32,
    pub big_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    ConnectionStatus(String),
    FishStatus(String),
    Stats(FishingStats),
    Stopped,
}

#[derive(Debug, Default)]
pub struct FishingEngine {
    pub stats: FishingStats,
}

impl FishingEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_stats(&mut self) {
        self.stats = FishingStats::default();
    }

    fn wait_balo_value(
        backend: &dyn EmulatorBackend,
        clock: &dyn Clock,
        addrs: &[usize],
        value: i32,
        timeout: Duration,
    ) -> Vec<usize> {
        let end = clock.now() + timeout;
        let mut hit = Vec::new();
        while clock.now() < end {
            hit = addrs
                .iter()
                .copied()
                .filter(|&a| backend.read_i32(a) == Ok(value))
                .collect();
            if !hit.is_empty() {
                clock.sleep(Duration::from_millis(200));
                return addrs
                    .iter()
                    .copied()
                    .filter(|&a| backend.read_i32(a) == Ok(value))
                    .collect();
            }
            clock.sleep(Duration::from_millis(100));
        }
        hit
    }

    fn sleep_interruptible(clock: &dyn Clock, dur: Duration, stop_flag: &AtomicBool) {
        let step = Duration::from_millis(50);
        let mut remaining = dur;
        while !remaining.is_zero() {
            if stop_flag.load(Ordering::Relaxed) {
                return;
            }
            let chunk = remaining.min(step);
            clock.sleep(chunk);
            remaining -= chunk;
        }
    }

    pub fn locate_balo(
        &mut self,
        backend: &mut dyn EmulatorBackend,
        clock: &dyn Clock,
        rod_slot: u8,
        emit: &mut dyn FnMut(UiEvent),
    ) -> Result<usize, String> {
        emit(UiEvent::FishStatus("Đang lấy dữ liệu cá...".to_string()));
        let frame = backend.capture_frame()?;
        if frame.is_balo_appear() {
            backend.click(ClickAction::OpenBalo)?;
            clock.sleep(DELAY_LONGER);
        } else {
            let msg = "Hãy mở màn hình chứa chấm than !".to_string();
            emit(UiEvent::FishStatus(msg.clone()));
            return Err(msg);
        }

        let candidates = backend.scan_balo_candidates()?;
        let mut balo_addrs =
            Self::wait_balo_value(backend, clock, &candidates, 300, Duration::from_secs(3));

        let mut rounds = 0;
        while balo_addrs.len() > 1 && rounds < 3 {
            rounds += 1;
            backend.click(ClickAction::CloseBalo)?;
            let closed =
                Self::wait_balo_value(backend, clock, &balo_addrs, 0, Duration::from_secs(3));
            if closed.is_empty() {
                break;
            }
            backend.click(ClickAction::OpenBalo)?;
            let opened =
                Self::wait_balo_value(backend, clock, &closed, 300, Duration::from_secs(3));
            if opened.is_empty() {
                balo_addrs = closed;
                break;
            }
            balo_addrs = opened;
        }

        let Some(&balo_addr) = balo_addrs.first() else {
            let msg = "Lấy dữ liệu cá thất bại !".to_string();
            emit(UiEvent::FishStatus(msg.clone()));
            let _ = backend.click(ClickAction::CloseBalo);
            return Err(msg);
        };

        if backend.read_i32(balo_addr).unwrap_or(-1) != 300 {
            backend.click(ClickAction::OpenBalo)?;
            let _ =
                Self::wait_balo_value(backend, clock, &[balo_addr], 300, Duration::from_secs(3));
        }
        clock.sleep(DELAY_LONGER);

        let is_not_holding_rod =
            |b: &dyn EmulatorBackend| b.read_i32(balo_addr + OFFSET_ROD).unwrap_or(0) == 0;
        if is_not_holding_rod(backend) {
            for _ in 0..2 {
                backend.click(ClickAction::InventorySlot(rod_slot))?;
                clock.sleep(DELAY_LONGER);
                if !is_not_holding_rod(backend) {
                    break;
                }
            }
            if is_not_holding_rod(backend) {
                let msg = format!("Không chọn được cần câu ở ô {rod_slot} !");
                emit(UiEvent::FishStatus(msg.clone()));
                let _ = backend.click(ClickAction::CloseBalo);
                return Err(msg);
            }
        } else if backend.read_i32(balo_addr).unwrap_or(-1) == 300 {
            backend.click(ClickAction::CloseBalo)?;
        }

        clock.sleep(DELAY);
        emit(UiEvent::FishStatus(
            "Lấy dữ liệu cá thành công !".to_string(),
        ));
        Ok(balo_addr)
    }

    pub fn solve_problem(&mut self, backend: &mut dyn EmulatorBackend) -> Result<(), String> {
        let frame = backend.capture_frame()?;
        if frame.is_popup_appear() {
            backend.click(ClickAction::ClosePopup)?;
        }
        Ok(())
    }

    pub fn store_fish(
        &mut self,
        backend: &mut dyn EmulatorBackend,
        clock: &dyn Clock,
        is_big_fish: bool,
        stop_flag: &AtomicBool,
        emit: &mut dyn FnMut(UiEvent),
    ) -> Result<(), String> {
        Self::sleep_interruptible(clock, DELAY_LONGER, stop_flag);
        if stop_flag.load(Ordering::Relaxed) {
            return Ok(());
        }

        let mut frame = backend.capture_frame()?;
        let wait_start = clock.now();
        while !stop_flag.load(Ordering::Relaxed) && !frame.is_popup_fish() {
            if clock.now().saturating_duration_since(wait_start) > STORE_TIMEOUT {
                backend.click(ClickAction::Store)?;
                return Ok(());
            }
            if frame.is_popup_appear() {
                backend.click(ClickAction::ClosePopup)?;
            }
            clock.sleep(Duration::from_millis(80));
            frame = backend.capture_frame()?;
        }

        if stop_flag.load(Ordering::Relaxed) {
            return Ok(());
        }

        clock.sleep(Duration::from_millis(150));
        let frame = backend.capture_frame()?;
        match frame.classify_fish(is_big_fish) {
            FishClassification::Trash => {
                self.stats.white_count += 1;
                emit(UiEvent::Stats(self.stats));
                backend.click(ClickAction::Store)?;
                return Ok(());
            }
            FishClassification::Card => {
                backend.click(ClickAction::OpenCard)?;
                return Ok(());
            }
            FishClassification::Rarity(rarity) => match rarity {
                FishRarity::Big => self.stats.big_count += 1,
                FishRarity::Vvip => self.stats.vvip_count += 1,
                FishRarity::Purple => self.stats.purple_count += 1,
                FishRarity::Blue => self.stats.blue_count += 1,
                FishRarity::Green => self.stats.green_count += 1,
                FishRarity::White => self.stats.white_count += 1,
            },
        }

        emit(UiEvent::Stats(self.stats));
        backend.click(ClickAction::Store)?;
        Ok(())
    }

    pub fn run_loop(
        &mut self,
        backend: &mut dyn EmulatorBackend,
        clock: &dyn Clock,
        balo_addr: usize,
        stop_flag: &AtomicBool,
        emit: &mut dyn FnMut(UiEvent),
    ) {
        let Ok(mut previous_state) = backend.read_i32(balo_addr + OFFSET_FISH_STATE) else {
            emit(UiEvent::Stopped);
            return;
        };
        let mut is_big_fish = false;
        let mut failed_count: u32 = 0;
        let mut stopped_by_failure = false;

        while !stop_flag.load(Ordering::Relaxed) {
            let Ok(state) = backend.read_i32(balo_addr + OFFSET_FISH_STATE) else {
                break;
            };

            match state {
                0 => {
                    if failed_count == 3 {
                        let _ = self.solve_problem(backend);
                    } else if failed_count == 5 {
                        emit(UiEvent::FishStatus("Lỗi thả cần 5 lần".to_string()));
                        stopped_by_failure = true;
                        break;
                    }
                    if previous_state == 9 {
                        self.stats.success_count += 1;
                        emit(UiEvent::Stats(self.stats));
                    } else if previous_state == 8 || previous_state == 12 {
                        self.stats.fail_count += 1;
                        emit(UiEvent::Stats(self.stats));
                    }
                    Self::sleep_interruptible(clock, DELAY, stop_flag);
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    emit(UiEvent::FishStatus("Đang rảnh".to_string()));
                    if backend.click(ClickAction::Fishing).is_err() {
                        break;
                    }
                    Self::sleep_interruptible(clock, Duration::from_secs(1), stop_flag);
                    previous_state = 0;
                    failed_count += 1;
                }
                1 => emit(UiEvent::FishStatus("Đang thả cần câu".to_string())),
                3 => {
                    emit(UiEvent::FishStatus("Đã thả cần câu".to_string()));
                    failed_count = 0;
                    is_big_fish = false;
                }
                4 => emit(UiEvent::FishStatus("Cá xuất hiện".to_string())),
                5 => {
                    emit(UiEvent::FishStatus("Cá cắn".to_string()));
                    if backend.click(ClickAction::Jump).is_err() {
                        break;
                    }
                    Self::sleep_interruptible(clock, DELAY, stop_flag);
                }
                6 => emit(UiEvent::FishStatus("Đang kéo cá".to_string())),
                7 => emit(UiEvent::FishStatus("Cá bay lên".to_string())),
                8 => {
                    previous_state = 8;
                    emit(UiEvent::FishStatus("Câu thất bại".to_string()));
                }
                9 => {
                    if previous_state == 9 {
                        if let Ok(frame) = backend.capture_frame() {
                            if frame.is_card() {
                                let _ = backend.click(ClickAction::OpenCard);
                                Self::sleep_interruptible(clock, DELAY, stop_flag);
                            } else if frame
                                .get_result_screen_img()
                                .is_some_and(|r| r.is_in_closeable_screen())
                            {
                                let _ = backend.click(ClickAction::OkOpenCard);
                                Self::sleep_interruptible(clock, DELAY, stop_flag);
                            } else if frame.is_popup_fish() {
                                let _ = backend.click(ClickAction::Store);
                                Self::sleep_interruptible(clock, DELAY, stop_flag);
                            } else if frame.is_opening_card() {
                                let _ = backend.click(ClickAction::OpenAllCard);
                                Self::sleep_interruptible(clock, DELAY, stop_flag);
                            } else if frame.is_popup_appear() {
                                let _ = backend.click(ClickAction::ClosePopup);
                                Self::sleep_interruptible(clock, DELAY, stop_flag);
                            }
                        }
                    } else {
                        emit(UiEvent::FishStatus("Câu thành công".to_string()));
                        if self
                            .store_fish(backend, clock, is_big_fish, stop_flag, emit)
                            .is_err()
                        {
                            break;
                        }
                        Self::sleep_interruptible(clock, DELAY, stop_flag);
                    }
                    previous_state = 9;
                }
                11 => {
                    Self::sleep_interruptible(clock, DELAY_LONGER, stop_flag);
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    emit(UiEvent::FishStatus("Cần hỏng".to_string()));
                    if backend.click(ClickAction::Repair).is_err() {
                        break;
                    }
                    Self::sleep_interruptible(clock, Duration::from_secs(1), stop_flag);
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    if backend.click(ClickAction::Repair).is_err() {
                        break;
                    }
                    Self::sleep_interruptible(clock, DELAY_LONGER, stop_flag);
                }
                12 => {
                    previous_state = 12;
                    emit(UiEvent::FishStatus("Đứt dây".to_string()));
                }
                15 => {
                    if previous_state != 15 {
                        emit(UiEvent::FishStatus("Cá vip cắn".to_string()));
                        if backend.click(ClickAction::Jump).is_err() {
                            break;
                        }
                        previous_state = 15;
                    }
                }
                16 => emit(UiEvent::FishStatus("Đang câu cá vip".to_string())),
                17 => {
                    emit(UiEvent::FishStatus("Cá vip đang lướt".to_string()));
                    if backend.click(ClickAction::Jump).is_err() {
                        break;
                    }
                    is_big_fish = true;
                    Self::sleep_interruptible(clock, DELAY, stop_flag);
                }
                18 => emit(UiEvent::FishStatus("Đang kéo cá vip".to_string())),
                20 => {
                    emit(UiEvent::FishStatus("Cá vip vào balo".to_string()));
                    is_big_fish = true;
                    Self::sleep_interruptible(clock, STATE_20_WAIT, stop_flag);
                }
                24 => {
                    emit(UiEvent::FishStatus("Cá choáng".to_string()));
                    if backend.click(ClickAction::Jump).is_err() {
                        break;
                    }
                }
                25 => emit(UiEvent::FishStatus("Cá hết choáng".to_string())),
                _ => {}
            }

            Self::sleep_interruptible(clock, POLL_INTERVAL, stop_flag);
        }

        if !stopped_by_failure {
            emit(UiEvent::FishStatus("Tạm dừng".to_string()));
        }
        emit(UiEvent::Stopped);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::{
        BALO_ARRAY, BLUE_ARRAY, FISH_ARRAY, FISH_POPUP_WHITE, GREEN_ARRAY,
        IN_CLOSEABLE_SCREEN_ARRAY, PURPLE_ARRAY, WHITE_ARRAY,
    };
    use std::cell::Cell;
    use std::collections::{HashMap, VecDeque};

    struct FakeClock {
        base: Instant,
        elapsed: Cell<Duration>,
    }

    impl FakeClock {
        fn new() -> Self {
            Self {
                base: Instant::now(),
                elapsed: Cell::new(Duration::ZERO),
            }
        }
    }

    impl Clock for FakeClock {
        fn sleep(&self, dur: Duration) {
            self.elapsed.set(self.elapsed.get() + dur);
        }

        fn now(&self) -> Instant {
            self.base + self.elapsed.get()
        }
    }

    fn make_frame(patches: &[(i32, i32, i32, i32, [u8; 3])]) -> BgrFrame {
        let mut data = vec![0u8; 1280 * 720 * 3];
        for &(x, y, w, h, bgr) in patches {
            for py in y..(y + h) {
                for px in x..(x + w) {
                    let idx = ((py as usize) * 1280 + (px as usize)) * 3;
                    data[idx..idx + 3].copy_from_slice(&bgr);
                }
            }
        }
        BgrFrame::from_bgr(1280, 720, data).expect("frame")
    }

    struct MockBackend {
        frames: VecDeque<BgrFrame>,
        default_frame: BgrFrame,
        clicks: Vec<ClickAction>,
        candidates: Vec<usize>,
        memory: HashMap<usize, i32>,
        balo_addr: usize,
    }

    impl MockBackend {
        fn new(balo_addr: usize) -> Self {
            Self {
                frames: VecDeque::new(),
                default_frame: make_frame(&[]),
                clicks: Vec::new(),
                candidates: vec![balo_addr],
                memory: HashMap::new(),
                balo_addr,
            }
        }
    }

    impl EmulatorBackend for MockBackend {
        fn capture_frame(&mut self) -> Result<BgrFrame, String> {
            Ok(self
                .frames
                .pop_front()
                .unwrap_or_else(|| self.default_frame.clone()))
        }

        fn click(&mut self, action: ClickAction) -> Result<(), String> {
            self.clicks.push(action);
            if action == ClickAction::CloseBalo {
                if self.candidates.contains(&self.balo_addr) {
                    self.memory.insert(self.balo_addr, 0);
                }
            } else if action == ClickAction::OpenBalo {
                if self.candidates.contains(&self.balo_addr) {
                    self.memory.insert(self.balo_addr, 300);
                }
            } else if matches!(action, ClickAction::InventorySlot(_)) {
                self.memory.insert(self.balo_addr + OFFSET_ROD, 1);
            }
            Ok(())
        }

        fn scan_balo_candidates(&mut self) -> Result<Vec<usize>, String> {
            Ok(self.candidates.clone())
        }

        fn read_i32(&self, addr: usize) -> Result<i32, String> {
            Ok(*self.memory.get(&addr).unwrap_or(&0))
        }
    }

    #[test]
    fn test_locate_balo_disambiguation_and_rod_equip() {
        let clock = FakeClock::new();
        let mut engine = FishingEngine::new();
        let mut events = Vec::new();

        // Missing balo icon fails immediately
        let mut missing = MockBackend::new(0x2000);
        let err = engine
            .locate_balo(&mut missing, &clock, 4, &mut |e| events.push(e))
            .expect_err("should fail without balo");
        assert!(err.contains("chấm than"));

        // 3 candidates: 0x1000 stays 300 (doesn't close), 0x2000 toggles 300->0->300, 0x3000 stays 0
        let mut backend = MockBackend::new(0x2000);
        backend.default_frame = make_frame(&[(1213, 390, 9, 9, BALO_ARRAY.0)]);
        backend.candidates = vec![0x1000, 0x2000, 0x3000];
        backend.memory.insert(0x1000, 300);
        backend.memory.insert(0x2000, 300);
        backend.memory.insert(0x3000, 0);
        backend.memory.insert(0x2000 + OFFSET_ROD, 0);

        events.clear();
        let addr = engine
            .locate_balo(&mut backend, &clock, 4, &mut |e| events.push(e))
            .expect("should resolve 0x2000");
        assert_eq!(addr, 0x2000);
        assert!(backend.clicks.contains(&ClickAction::OpenBalo));
        assert!(backend.clicks.contains(&ClickAction::CloseBalo));
        assert!(backend.clicks.contains(&ClickAction::InventorySlot(4)));
        assert!(events
            .iter()
            .any(|e| matches!(e, UiEvent::FishStatus(s) if s == "Lấy dữ liệu cá thành công !")));
    }

    #[test]
    fn test_fsm_failure_thresholds_and_timeouts() {
        struct ThresholdBackend {
            base: MockBackend,
            captures: usize,
        }
        impl EmulatorBackend for ThresholdBackend {
            fn capture_frame(&mut self) -> Result<BgrFrame, String> {
                self.captures += 1;
                Ok(make_frame(&[(580, 545, 1, 1, IN_CLOSEABLE_SCREEN_ARRAY.0)]))
            }
            fn click(&mut self, action: ClickAction) -> Result<(), String> {
                self.base.click(action)
            }
            fn scan_balo_candidates(&mut self) -> Result<Vec<usize>, String> {
                Ok(vec![])
            }
            fn read_i32(&self, addr: usize) -> Result<i32, String> {
                self.base.read_i32(addr)
            }
        }

        let clock = FakeClock::new();
        let stop = AtomicBool::new(false);
        let mut engine = FishingEngine::new();
        let mut b = ThresholdBackend {
            base: MockBackend::new(0x1000),
            captures: 0,
        };
        b.base.memory.insert(0x1000 + OFFSET_FISH_STATE, 0);
        let mut events = Vec::new();
        engine.run_loop(&mut b, &clock, 0x1000, &stop, &mut |e| events.push(e));

        assert_eq!(b.captures, 1);
        assert!(b.base.clicks.contains(&ClickAction::ClosePopup));
        assert_eq!(
            b.base
                .clicks
                .iter()
                .filter(|c| **c == ClickAction::Fishing)
                .count(),
            5
        );
        assert!(events
            .iter()
            .any(|e| matches!(e, UiEvent::FishStatus(s) if s == "Lỗi thả cần 5 lần")));
        assert!(matches!(events.last(), Some(UiEvent::Stopped)));

        // 2. store_fish 5-second timeout calls Store and exits cleanly
        struct TimeoutBackend {
            base: MockBackend,
            first_read: Cell<bool>,
            stop: std::sync::Arc<AtomicBool>,
        }
        impl EmulatorBackend for TimeoutBackend {
            fn capture_frame(&mut self) -> Result<BgrFrame, String> {
                Ok(make_frame(&[]))
            }
            fn click(&mut self, action: ClickAction) -> Result<(), String> {
                self.base.click(action)?;
                if action == ClickAction::Store {
                    self.stop.store(true, Ordering::Relaxed);
                }
                Ok(())
            }
            fn scan_balo_candidates(&mut self) -> Result<Vec<usize>, String> {
                Ok(vec![])
            }
            fn read_i32(&self, addr: usize) -> Result<i32, String> {
                if addr == 0x1000 + OFFSET_FISH_STATE {
                    if self.first_read.get() {
                        self.first_read.set(false);
                        return Ok(3);
                    }
                    return Ok(9);
                }
                Ok(0)
            }
        }

        let stop2 = std::sync::Arc::new(AtomicBool::new(false));
        let mut tb = TimeoutBackend {
            base: MockBackend::new(0x1000),
            first_read: Cell::new(true),
            stop: stop2.clone(),
        };
        let mut engine2 = FishingEngine::new();
        let mut events2 = Vec::new();
        engine2.run_loop(&mut tb, &clock, 0x1000, &stop2, &mut |e| events2.push(e));
        assert!(tb.base.clicks.contains(&ClickAction::Store));
        assert!(matches!(events2.last(), Some(UiEvent::Stopped)));
    }

    #[test]
    fn test_fsm_all_game_states_and_stop_cancellation() {
        let clock = FakeClock::new();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();

        // First element is read as initial previous_state; subsequent elements drive loop iterations.
        let states = vec![
            0,  // initial previous_state
            1,  // Đang thả cần câu
            3,  // Đã thả cần câu
            4,  // Cá xuất hiện
            5,  // Cá cắn -> Jump
            6,  // Đang kéo cá
            7,  // Cá bay lên
            9,  // Câu thành công (first) -> store_fish (Green)
            9,  // repeat state 9 -> is_card -> OpenCard
            0,  // prev==9 -> success_count += 1
            15, // Cá vip cắn -> Jump
            16, // Đang câu cá vip
            17, // Cá vip đang lướt -> Jump, is_big_fish = true
            18, // Đang kéo cá vip
            24, // Cá choáng -> Jump
            25, // Cá hết choáng
            20, // Cá vip vào balo
            9,  // Câu thành công -> Big
            0,  // prev==9 -> success_count += 1
            8,  // Câu thất bại
            0,  // prev==8 -> fail_count += 1
            11, // Cần hỏng -> Repair
            12, // Đứt dây
            0,  // prev==12 -> fail_count += 1
        ];

        struct SeqBackend {
            states: Vec<i32>,
            idx: Cell<usize>,
            clicks: Vec<ClickAction>,
            capture_idx: usize,
            stop: std::sync::Arc<AtomicBool>,
        }

        impl EmulatorBackend for SeqBackend {
            fn capture_frame(&mut self) -> Result<BgrFrame, String> {
                self.capture_idx += 1;
                let f = match self.capture_idx {
                    1 | 2 => make_frame(&[
                        (1200, 170, 9, 9, FISH_POPUP_WHITE.0),
                        (1064, 434, 1, 1, FISH_ARRAY.0),
                        (1024, 262, 9, 9, GREEN_ARRAY.0),
                    ]),
                    3 => make_frame(&[
                        (950, 560, 9, 9, IN_CLOSEABLE_SCREEN_ARRAY.0),
                        (1105, 560, 9, 9, IN_CLOSEABLE_SCREEN_ARRAY.0),
                    ]),
                    _ => make_frame(&[
                        (1200, 170, 9, 9, FISH_POPUP_WHITE.0),
                        (1064, 434, 1, 1, FISH_ARRAY.0),
                        (1024, 262, 9, 9, WHITE_ARRAY.0),
                    ]),
                };
                Ok(f)
            }

            fn click(&mut self, action: ClickAction) -> Result<(), String> {
                self.clicks.push(action);
                Ok(())
            }

            fn scan_balo_candidates(&mut self) -> Result<Vec<usize>, String> {
                Ok(vec![])
            }

            fn read_i32(&self, addr: usize) -> Result<i32, String> {
                if addr == 0x1000 + OFFSET_FISH_STATE {
                    let i = self.idx.get();
                    let s = *self.states.get(i).unwrap_or(&0);
                    if i + 1 < self.states.len() {
                        self.idx.set(i + 1);
                    } else {
                        self.stop.store(true, Ordering::Relaxed);
                    }
                    return Ok(s);
                }
                Ok(0)
            }
        }

        let mut backend = SeqBackend {
            states,
            idx: Cell::new(0),
            clicks: Vec::new(),
            capture_idx: 0,
            stop: stop_clone,
        };
        let mut engine = FishingEngine::new();
        let mut statuses = Vec::new();
        engine.run_loop(&mut backend, &clock, 0x1000, &stop, &mut |e| {
            if let UiEvent::FishStatus(s) = e {
                statuses.push(s);
            }
        });

        assert_eq!(engine.stats.success_count, 2);
        assert_eq!(engine.stats.fail_count, 2);
        assert_eq!(engine.stats.green_count, 1);
        assert_eq!(engine.stats.big_count, 1);
        assert!(backend.clicks.contains(&ClickAction::OpenCard));
        assert!(backend.clicks.contains(&ClickAction::Repair));
        assert!(statuses.contains(&"Cá vip cắn".to_string()));
        assert!(statuses.contains(&"Cá choáng".to_string()));
        assert!(statuses.contains(&"Cần hỏng".to_string()));
        assert!(statuses.contains(&"Tạm dừng".to_string()));

        let _ = (BLUE_ARRAY, PURPLE_ARRAY);
    }
}
