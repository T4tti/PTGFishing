use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ltfishing_core::emu::{EmuProcess, EmuType};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetClassNameW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::{HKEY, RegKey};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const HEADLESS_PROCESS_NAMES: &[&str] = &[
    "ld9boxheadless.exe",
    "ldvboxheadless.exe",
    "vboxheadless.exe",
    "memuheadless.exe",
];

const IGNORED_WINDOW_TITLES: &[&str] = &[
    "Default IME",
    "MSCTFIME UI",
    "GDI+ Window",
    "qt_gl_internal_widget",
];

#[derive(Debug, Default, Clone)]
pub struct EmuInventory {
    pub emus: Vec<EmuProcess>,
    pub headless: Vec<EmuProcess>,
    pub named_windows: Vec<EmuProcess>,
}

fn player_emu_type(process_name_lower: &str) -> Option<EmuType> {
    match process_name_lower {
        "dnplayer.exe" => Some(EmuType::Ld),
        "memu.exe" => Some(EmuType::Memu),
        _ => None,
    }
}

fn is_headless_process(process_name_lower: &str) -> bool {
    HEADLESS_PROCESS_NAMES.contains(&process_name_lower)
        || process_name_lower.ends_with("headless.exe")
}

pub fn parse_leidian_comment(cmdline: &[String]) -> Option<i32> {
    for idx in 0..cmdline.len().saturating_sub(1) {
        if cmdline[idx] == "--comment" {
            let val = cmdline[idx + 1].trim();
            if val.len() > 7 && val[..7].eq_ignore_ascii_case("leidian") {
                if let Ok(vm_idx) = val[7..].parse::<i32>() {
                    return Some(vm_idx);
                }
            }
        }
    }
    None
}

pub fn parse_ldconsole_list2_line(
    line: &str,
    vm_headless_map: &HashMap<i32, u32>,
) -> Option<EmuProcess> {
    let parts: Vec<&str> = line.split(',').collect();
    if parts.len() < 7 {
        return None;
    }

    let vm_index = parts[0].trim().parse::<i32>().unwrap_or(-1);
    let title = parts[1].trim();
    let top_hwnd = parts[2].trim().parse::<isize>().unwrap_or(0);
    let bind_hwnd = parts[3].trim().parse::<isize>().unwrap_or(0);
    let mut vbox_pid = parts[6].trim().parse::<i64>().unwrap_or(-1);

    if vbox_pid <= 0 {
        if let Some(&mapped_pid) = vm_headless_map.get(&vm_index) {
            vbox_pid = i64::from(mapped_pid);
        }
    }

    if vbox_pid <= 0 {
        return None;
    }

    Some(EmuProcess {
        display_name: format!("{title} - LD"),
        create_time: vm_index.max(0) as f64,
        emu_type: Some(EmuType::Ld),
        headless_pid: u32::try_from(vbox_pid).ok(),
        hwnd: (top_hwnd > 0).then_some(top_hwnd),
        render_hwnd: (bind_hwnd > 0).then_some(bind_hwnd),
    })
}

fn find_ldconsole_paths(running_dnplayer_exes: &[PathBuf]) -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    for exe in running_dnplayer_exes {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("ldconsole.exe"));
        }
    }

    let reg_roots: &[(HKEY, &str)] = &[
        (HKEY_CURRENT_USER, r"Software\XuanZhi"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\XuanZhi"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\XuanZhi"),
    ];
    for &(hive, subkey_path) in reg_roots {
        if let Ok(root_key) = RegKey::predef(hive).open_subkey(subkey_path) {
            for child_name in root_key.enum_keys().flatten() {
                if let Ok(child_key) = root_key.open_subkey(child_name) {
                    if let Ok(install_dir) = child_key.get_value::<String, _>("InstallDir") {
                        if !install_dir.is_empty() {
                            candidates.push(Path::new(&install_dir).join("ldconsole.exe"));
                        }
                    }
                }
            }
        }
    }

    for common in [
        r"D:\LDPlayer\LDPlayer14\ldconsole.exe",
        r"D:\LDPlayer\LDPlayer9\ldconsole.exe",
        r"D:\LDPlayer\LDPlayer4.0\ldconsole.exe",
        r"C:\LDPlayer\LDPlayer9\ldconsole.exe",
        r"C:\LDPlayer\LDPlayer4.0\ldconsole.exe",
    ] {
        candidates.push(PathBuf::from(common));
    }

    let mut unique = Vec::new();
    let mut seen = HashSet::new();
    for path in candidates {
        let key = path.to_string_lossy().to_ascii_lowercase();
        if !seen.contains(&key) && path.is_file() {
            seen.insert(key);
            unique.push(path);
        }
    }
    unique
}

fn is_parenthesized_title(title: &str) -> bool {
    title.starts_with('(') && title.ends_with(')') && title.len() >= 2 && !title.contains('\n')
}

fn get_window_text(hwnd: HWND) -> String {
    // SAFETY: `hwnd` is a valid window handle supplied by `EnumWindows`; `len` only sizes our buffer.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    // SAFETY: `buf` is non-empty and sized to `len + 1` UTF-16 code units.
    let written = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if written <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..written as usize])
}

fn get_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: `buf` is a valid stack buffer of 256 `u16`s.
    let written = unsafe { GetClassNameW(hwnd, &mut buf) };
    if written <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..written as usize])
}

fn find_child_render_hwnd(parent: HWND) -> Option<isize> {
    // SAFETY: `parent` is a valid HWND and all string literals are null-terminated UTF-16 (`w!`).
    let child = unsafe {
        FindWindowExW(parent, HWND::default(), w!("RenderWindow"), w!("TheRender"))
            .ok()
            .filter(|h| !h.is_invalid())
            .or_else(|| {
                FindWindowExW(parent, HWND::default(), PCWSTR::null(), w!("TheRender"))
                    .ok()
                    .filter(|h| !h.is_invalid())
            })
            .or_else(|| {
                FindWindowExW(parent, HWND::default(), PCWSTR::null(), PCWSTR::null())
                    .ok()
                    .filter(|h| !h.is_invalid())
            })
    };
    child.map(|h| h.0 as isize)
}

fn is_valid_emulator_window(hwnd: HWND, emu_type: EmuType) -> bool {
    // SAFETY: `hwnd` is supplied by `EnumWindows`.
    if unsafe { !IsWindowVisible(hwnd).as_bool() } {
        return false;
    }
    let title = get_window_text(hwnd);
    let title = title.trim();
    if title.is_empty() || IGNORED_WINDOW_TITLES.contains(&title) {
        return false;
    }
    let class_name = get_class_name(hwnd);
    // SAFETY: `hwnd` is a valid HWND and `TheRender` is null-terminated.
    let has_the_render = unsafe {
        FindWindowExW(hwnd, HWND::default(), PCWSTR::null(), w!("TheRender"))
            .ok()
            .is_some_and(|h| !h.is_invalid())
    };
    match emu_type {
        EmuType::Ld => {
            if class_name == "LDPlayerMainFrame" || has_the_render {
                return true;
            }
        }
        EmuType::Memu => {
            if has_the_render || is_parenthesized_title(title) {
                return true;
            }
        }
    }
    is_parenthesized_title(title)
}

struct EnumContext<'a> {
    emus: &'a [EmuProcess],
    ld_by_title: &'a mut HashMap<String, EmuProcess>,
    seen_names: HashSet<String>,
    results: Vec<EmuProcess>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to `EnumContext` which outlives `EnumWindows` synchronously.
    let ctx = unsafe { &mut *(lparam.0 as *mut EnumContext<'_>) };
    let mut pid: u32 = 0;
    // SAFETY: `pid` is a valid mutable `u32` out pointer.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }

    for emu in ctx.emus {
        let Some(emu_type) = emu.emu_type else {
            continue;
        };
        if emu.headless_pid == Some(pid) && is_valid_emulator_window(hwnd, emu_type) {
            let title = get_window_text(hwnd).trim().to_string();
            let suffix = match emu_type {
                EmuType::Ld => "LD",
                EmuType::Memu => "MEMU",
            };
            let display_name = format!("{title} - {suffix}");
            if ctx.seen_names.contains(&display_name) {
                return BOOL(1);
            }
            ctx.seen_names.insert(display_name.clone());
            let render_hwnd = find_child_render_hwnd(hwnd);

            if let Some(mut entry) = ctx.ld_by_title.remove(&display_name) {
                entry.hwnd = Some(hwnd.0 as isize);
                entry.render_hwnd = render_hwnd.or(entry.render_hwnd);
                ctx.results.push(entry);
            } else {
                ctx.results.push(EmuProcess {
                    display_name,
                    create_time: emu.create_time,
                    emu_type: Some(emu_type),
                    headless_pid: None,
                    hwnd: Some(hwnd.0 as isize),
                    render_hwnd,
                });
            }
        }
    }

    BOOL(1)
}

pub fn discover_emulators() -> EmuInventory {
    let mut sys = System::new();
    let refresh_kind = ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::Always)
        .with_cmd(UpdateKind::Always);
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind);

    let mut emus = Vec::new();
    let mut headless = Vec::new();
    let mut dnplayer_exes = Vec::new();
    let mut vm_headless_map = HashMap::new();
    let mut pid_create_time = HashMap::new();

    for (pid, proc_) in sys.processes() {
        let pid_u32 = pid.as_u32();
        let pname = proc_.name().to_string_lossy().to_ascii_lowercase();
        let ctime = proc_.start_time() as f64;
        pid_create_time.insert(pid_u32, ctime);

        if let Some(emu_type) = player_emu_type(&pname) {
            if pname == "dnplayer.exe" {
                if let Some(exe) = proc_.exe() {
                    dnplayer_exes.push(exe.to_path_buf());
                }
            }
            emus.push(EmuProcess {
                display_name: pid_u32.to_string(),
                create_time: ctime,
                emu_type: Some(emu_type),
                headless_pid: Some(pid_u32),
                hwnd: None,
                render_hwnd: None,
            });
        } else if is_headless_process(&pname) {
            let h_type = if pname.contains("memu") {
                EmuType::Memu
            } else {
                EmuType::Ld
            };
            let cmdline: Vec<String> = proc_
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy().into_owned())
                .collect();
            if let Some(vm_idx) = parse_leidian_comment(&cmdline) {
                vm_headless_map.insert(vm_idx, pid_u32);
            }
            headless.push(EmuProcess {
                display_name: pid_u32.to_string(),
                create_time: ctime,
                emu_type: Some(h_type),
                headless_pid: Some(pid_u32),
                hwnd: None,
                render_hwnd: None,
            });
        }
    }

    let mut ld_by_title = HashMap::new();
    let mut ld_order = Vec::new();
    for ldconsole in find_ldconsole_paths(&dnplayer_exes) {
        if let Ok(out) = Command::new(&ldconsole)
            .arg("list2")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for line in stdout.lines() {
                    if let Some(mut entry) = parse_ldconsole_list2_line(line, &vm_headless_map) {
                        if let Some(hpid) = entry.headless_pid {
                            if let Some(&ctime) = pid_create_time.get(&hpid) {
                                entry.create_time = ctime;
                            }
                        }
                        ld_order.push(entry.display_name.clone());
                        ld_by_title.insert(entry.display_name.clone(), entry);
                    }
                }
            }
        }
    }

    let mut ctx = EnumContext {
        emus: &emus,
        ld_by_title: &mut ld_by_title,
        seen_names: HashSet::new(),
        results: Vec::new(),
    };
    let lparam = LPARAM(&mut ctx as *mut EnumContext<'_> as isize);
    // SAFETY: `ctx` lives on the stack for the entire synchronous `EnumWindows` call.
    let _ = unsafe { EnumWindows(Some(enum_windows_proc), lparam) };

    let mut named_windows = ctx.results;
    for title in ld_order {
        if !ctx.seen_names.contains(&title) {
            if let Some(entry) = ctx.ld_by_title.remove(&title) {
                ctx.seen_names.insert(title);
                named_windows.push(entry);
            }
        }
    }

    let sort_by_time = |list: &mut Vec<EmuProcess>| {
        list.sort_by(|a, b| a.create_time.total_cmp(&b.create_time));
    };
    sort_by_time(&mut emus);
    sort_by_time(&mut headless);
    sort_by_time(&mut named_windows);

    EmuInventory {
        emus,
        headless,
        named_windows,
    }
}

pub fn find_emulator_entry<'a>(inv: &'a EmuInventory, emu_name: &str) -> Option<&'a EmuProcess> {
    inv.named_windows
        .iter()
        .find(|e| e.display_name == emu_name)
}

pub fn resolve_headless_pid(inv: &EmuInventory, emu_name: &str) -> Option<u32> {
    let entry = find_emulator_entry(inv, emu_name);
    if let Some(e) = entry {
        if let Some(pid) = e.headless_pid {
            return Some(pid);
        }
        if let Some(emu_type) = e.emu_type {
            let same_type_names: Vec<&EmuProcess> = inv
                .named_windows
                .iter()
                .filter(|w| w.emu_type == Some(emu_type))
                .collect();
            let same_type_headless: Vec<&EmuProcess> = inv
                .headless
                .iter()
                .filter(|h| h.emu_type == Some(emu_type))
                .collect();
            for (idx, w) in same_type_names.iter().enumerate() {
                if w.display_name == emu_name {
                    if let Some(h) = same_type_headless.get(idx) {
                        return h.headless_pid;
                    }
                }
            }
        }
    }

    for (idx, w) in inv.named_windows.iter().enumerate() {
        if w.display_name == emu_name {
            if let Some(h) = inv.headless.get(idx) {
                return h.headless_pid;
            }
        }
    }

    inv.headless.first().and_then(|h| h.headless_pid)
}

pub fn is_device_locked() -> bool {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.processes()
        .values()
        .any(|p| p.name().to_string_lossy().eq_ignore_ascii_case("logonui.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_leidian_comment() {
        let args = vec![
            "Ld9BoxHeadless.exe".to_string(),
            "--comment".to_string(),
            "leidian2".to_string(),
            "--startvm".to_string(),
            "leidian2".to_string(),
        ];
        assert_eq!(parse_leidian_comment(&args), Some(2));

        let upper = vec!["--comment".to_string(), "LEIDIAN0".to_string()];
        assert_eq!(parse_leidian_comment(&upper), Some(0));

        let missing = vec!["--comment".to_string(), "other".to_string()];
        assert_eq!(parse_leidian_comment(&missing), None);
        assert_eq!(parse_leidian_comment(&[]), None);
    }

    #[test]
    fn test_parse_ldconsole_list2_line() {
        let mut map = HashMap::new();
        map.insert(0, 9999);

        let line = "0,LDPlayer,12345,67890,1,4000,5000";
        let entry = parse_ldconsole_list2_line(line, &map).expect("valid line");
        assert_eq!(entry.display_name, "LDPlayer - LD");
        assert_eq!(entry.emu_type, Some(EmuType::Ld));
        assert_eq!(entry.headless_pid, Some(5000));
        assert_eq!(entry.hwnd, Some(12345));
        assert_eq!(entry.render_hwnd, Some(67890));

        let fallback_line = "0,LDPlayer-0,-1,0,1,4000,-1";
        let entry2 = parse_ldconsole_list2_line(fallback_line, &map).expect("fallback pid");
        assert_eq!(entry2.headless_pid, Some(9999));
        assert_eq!(entry2.hwnd, None);
        assert_eq!(entry2.render_hwnd, None);

        assert_eq!(parse_ldconsole_list2_line("0,too,short", &map), None);
    }

    #[test]
    fn test_resolve_headless_pid_tiers() {
        let inv = EmuInventory {
            emus: vec![],
            headless: vec![
                EmuProcess {
                    display_name: "100".into(),
                    create_time: 1.0,
                    emu_type: Some(EmuType::Ld),
                    headless_pid: Some(100),
                    hwnd: None,
                    render_hwnd: None,
                },
                EmuProcess {
                    display_name: "200".into(),
                    create_time: 2.0,
                    emu_type: Some(EmuType::Memu),
                    headless_pid: Some(200),
                    hwnd: None,
                    render_hwnd: None,
                },
            ],
            named_windows: vec![
                EmuProcess {
                    display_name: "Direct - LD".into(),
                    create_time: 1.0,
                    emu_type: Some(EmuType::Ld),
                    headless_pid: Some(777),
                    hwnd: None,
                    render_hwnd: None,
                },
                EmuProcess {
                    display_name: "MemuWin - MEMU".into(),
                    create_time: 2.0,
                    emu_type: Some(EmuType::Memu),
                    headless_pid: None,
                    hwnd: None,
                    render_hwnd: None,
                },
            ],
        };

        assert_eq!(resolve_headless_pid(&inv, "Direct - LD"), Some(777));
        assert_eq!(resolve_headless_pid(&inv, "MemuWin - MEMU"), Some(200));
        assert_eq!(resolve_headless_pid(&inv, "Unknown"), Some(100));
        assert_eq!(resolve_headless_pid(&EmuInventory::default(), "Any"), None);
    }
}
