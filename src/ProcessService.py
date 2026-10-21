import ctypes
import os
import re
import subprocess
import winreg
import psutil
import pymem
import pymem.memory
import pymem.pattern
import win32gui
import win32process
import EmuProcessModel

PLAYER_PROCESS_MAP = {
    'dnplayer.exe': 'LD',
    'memu.exe': 'MEMU',
}

HEADLESS_PROCESS_NAMES = {
    'ld9boxheadless.exe',
    'ldvboxheadless.exe',
    'vboxheadless.exe',
    'memuheadless.exe',
}

IGNORED_WINDOW_TITLES = {
    'Default IME',
    'MSCTFIME UI',
    'GDI+ Window',
    'qt_gl_internal_widget',
}


def _find_ldconsole_paths() -> list[str]:
    candidates = []

    # 1. Check running dnplayer.exe directories
    for proc in psutil.process_iter(['name', 'exe']):
        try:
            if (proc.info['name'] or '').lower() == 'dnplayer.exe' and proc.info['exe']:
                emu_dir = os.path.dirname(proc.info['exe'])
                candidates.append(os.path.join(emu_dir, 'ldconsole.exe'))
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass

    # 2. Check Windows Registry for XuanZhi LDPlayer installations
    reg_roots = [
        (winreg.HKEY_CURRENT_USER, r'Software\XuanZhi'),
        (winreg.HKEY_LOCAL_MACHINE, r'SOFTWARE\XuanZhi'),
        (winreg.HKEY_LOCAL_MACHINE, r'SOFTWARE\WOW6432Node\XuanZhi'),
    ]
    for hive, subkey_path in reg_roots:
        try:
            with winreg.OpenKey(hive, subkey_path) as root_key:
                i = 0
                while True:
                    try:
                        child_name = winreg.EnumKey(root_key, i)
                        i += 1
                        with winreg.OpenKey(root_key, child_name) as child_key:
                            install_dir, _ = winreg.QueryValueEx(child_key, 'InstallDir')
                            if install_dir:
                                candidates.append(os.path.join(install_dir, 'ldconsole.exe'))
                    except OSError:
                        break
        except OSError:
            pass

    # 3. Check common LDPlayer folders
    candidates.extend([
        r'D:\LDPlayer\LDPlayer14\ldconsole.exe',
        r'D:\LDPlayer\LDPlayer9\ldconsole.exe',
        r'D:\LDPlayer\LDPlayer4.0\ldconsole.exe',
        r'C:\LDPlayer\LDPlayer9\ldconsole.exe',
        r'C:\LDPlayer\LDPlayer4.0\ldconsole.exe',
    ])

    unique_paths = []
    seen = set()
    for path in candidates:
        norm = os.path.normcase(os.path.abspath(path))
        if norm not in seen and os.path.isfile(path):
            seen.add(norm)
            unique_paths.append(path)
    return unique_paths


def _get_headless_vm_index_map() -> dict[int, int]:
    """Map LDPlayer VM index (from '--comment leidian<N>') to its Headless PID."""
    vm_map = {}
    for proc in psutil.process_iter(['pid', 'name', 'cmdline']):
        try:
            pname = (proc.info['name'] or '').lower()
            if pname in HEADLESS_PROCESS_NAMES or pname.endswith('headless.exe'):
                cmdline = proc.info['cmdline'] or []
                for idx, arg in enumerate(cmdline):
                    if arg == '--comment' and idx + 1 < len(cmdline):
                        comment = cmdline[idx + 1]
                        m = re.match(r'^leidian(\d+)$', comment, re.IGNORECASE)
                        if m:
                            vm_map[int(m.group(1))] = proc.info['pid']
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
    return vm_map


def _discover_ldplayer_via_console() -> list[EmuProcessModel.EmuProcess]:
    """Use ldconsole.exe list2 + headless cmdline to pair LDPlayer windows with their VBox Headless PID."""
    discovered = []
    vm_headless_map = _get_headless_vm_index_map()

    for ldconsole in _find_ldconsole_paths():
        try:
            res = subprocess.run(
                [ldconsole, 'list2'],
                capture_output=True,
                text=True,
                encoding='utf-8',
                errors='ignore',
                timeout=2,
                creationflags=subprocess.CREATE_NO_WINDOW,
            )
            if res.returncode != 0 or not res.stdout:
                continue
            for line in res.stdout.strip().splitlines():
                parts = line.split(',')
                if len(parts) < 7:
                    continue
                index_str, title, top_hwnd_str, bind_hwnd_str, _, player_pid_str, vbox_pid_str = parts[:7]
                vm_index = int(index_str) if index_str.lstrip('-').isdigit() else -1
                player_pid = int(player_pid_str)
                vbox_pid = int(vbox_pid_str)
                top_hwnd = int(top_hwnd_str)
                bind_hwnd = int(bind_hwnd_str)

                # If ldconsole returned -1 for vbox_pid (e.g. different desktop/privilege), match via '--comment leidian<N>'
                if vbox_pid <= 0 and vm_index in vm_headless_map:
                    vbox_pid = vm_headless_map[vm_index]

                if vbox_pid > 0:
                    try:
                        ctime = psutil.Process(vbox_pid).create_time()
                    except Exception:
                        ctime = float(max(0, vm_index))
                    display_name = f'{title} - LD'
                    discovered.append(
                        EmuProcessModel.EmuProcess(
                            att=display_name,
                            time=ctime,
                            emuType='LD',
                            headlessPid=vbox_pid,
                            hwnd=top_hwnd if top_hwnd > 0 else None,
                            renderHwnd=bind_hwnd if bind_hwnd > 0 else None,
                        )
                    )
        except Exception:
            pass
    return discovered


def getMEmuProcess():
    EmuProcessModel.EmuDatabase.clearMEmuList()
    tempEmuList = []
    tempHeadlessList = []

    for proc in psutil.process_iter(['pid', 'name', 'create_time']):
        try:
            pname = (proc.info['name'] or '').lower()
            pid = proc.info['pid']
            ctime = proc.info['create_time'] or 0.0
            if pname in PLAYER_PROCESS_MAP:
                emu_type = PLAYER_PROCESS_MAP[pname]
                tempEmuList.append(
                    EmuProcessModel.EmuProcess(pid, ctime, emu_type)
                )
            elif pname in HEADLESS_PROCESS_NAMES or pname.endswith('headless.exe'):
                headless_type = 'MEMU' if 'memu' in pname else 'LD'
                tempHeadlessList.append(
                    EmuProcessModel.EmuProcess(pid, ctime, headless_type)
                )
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass

    EmuProcessModel.EmuDatabase.emuList = tempEmuList
    EmuProcessModel.EmuDatabase.headlessList = tempHeadlessList
    get_window_name_from_pid()
    EmuProcessModel.EmuDatabase.sortByTime()
    print('Get done')


def isDeviceLocked():
    for proc in psutil.process_iter(['name']):
        try:
            if (proc.info['name'] or '').lower() == 'logonui.exe':
                return True
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
    return False


def _is_valid_emulator_window(hwnd: int, emu_type: str) -> bool:
    if not win32gui.IsWindowVisible(hwnd):
        return False
    title = win32gui.GetWindowText(hwnd).strip()
    if not title or title in IGNORED_WINDOW_TITLES:
        return False
    class_name = win32gui.GetClassName(hwnd)
    if emu_type == 'LD':
        if class_name == 'LDPlayerMainFrame':
            return True
        render_child = win32gui.FindWindowEx(hwnd, None, None, 'TheRender')
        if render_child:
            return True
    elif emu_type == 'MEMU':
        render_child = win32gui.FindWindowEx(hwnd, None, None, 'TheRender')
        if render_child or re.match(r'^\(.*\)$', title):
            return True
    return re.match(r'^\(.*\)$', title) is not None


def get_window_name_from_pid():
    ld_console_entries = _discover_ldplayer_via_console()
    ld_by_title = {entry.att: entry for entry in ld_console_entries}

    matching_windows = []
    seen_names = set()

    def enum_windows_callback(hwnd, windows: list):
        try:
            _, cpid = win32process.GetWindowThreadProcessId(hwnd)
            for emu in EmuProcessModel.EmuDatabase.emuList:
                if cpid == emu.att and _is_valid_emulator_window(hwnd, emu.emuType):
                    title = win32gui.GetWindowText(hwnd).strip()
                    display_name = f'{title} - {emu.emuType}'
                    if display_name in seen_names:
                        return True
                    seen_names.add(display_name)

                    render_hwnd = (
                        win32gui.FindWindowEx(hwnd, None, 'RenderWindow', 'TheRender')
                        or win32gui.FindWindowEx(hwnd, None, None, 'TheRender')
                        or win32gui.FindWindowEx(hwnd, None, None, None)
                    )

                    if display_name in ld_by_title:
                        entry = ld_by_title[display_name]
                        entry.hwnd = hwnd
                        entry.renderHwnd = render_hwnd or entry.renderHwnd
                        windows.append(entry)
                    else:
                        windows.append(
                            EmuProcessModel.EmuProcess(
                                att=display_name,
                                time=emu.time,
                                emuType=emu.emuType,
                                hwnd=hwnd,
                                renderHwnd=render_hwnd,
                            )
                        )
        except Exception:
            pass
        return True

    try:
        win32gui.EnumWindows(enum_windows_callback, matching_windows)
    except Exception:
        pass

    # Include any running LDPlayer instance found via ldconsole/cmdline that wasn't caught by EnumWindows
    for entry in ld_console_entries:
        if entry.att not in seen_names:
            seen_names.add(entry.att)
            matching_windows.append(entry)

    EmuProcessModel.EmuDatabase.emuNameList = matching_windows

    for emu in EmuProcessModel.EmuDatabase.emuList:
        print(f'emu - {emu.att} - {emu.emuType}')
    for emu in EmuProcessModel.EmuDatabase.headlessList:
        print(f'head - {emu.att} - {emu.emuType}')
    for emu in EmuProcessModel.EmuDatabase.emuNameList:
        print(f'name - {emu.att} - {emu.emuType} (headlessPID={emu.headlessPid})')


def getEmulatorEntry(emuName: str) -> EmuProcessModel.EmuProcess | None:
    for entry in EmuProcessModel.EmuDatabase.emuNameList:
        if entry.att == emuName:
            return entry
    return None


def getHeadlessID(memuName: str):
    # 1. Direct match from ldconsole / '--comment leidian<N>' discovery
    entry = getEmulatorEntry(memuName)
    if entry and entry.headlessPid:
        return entry.headlessPid

    # 2. Match by emulator type & sorted creation order
    if entry and entry.emuType:
        same_type_names = [
            e for e in EmuProcessModel.EmuDatabase.emuNameList if e.emuType == entry.emuType
        ]
        same_type_headless = [
            h for h in EmuProcessModel.EmuDatabase.headlessList if h.emuType == entry.emuType
        ]
        for idx, e in enumerate(same_type_names):
            if e.att == memuName and idx < len(same_type_headless):
                return same_type_headless[idx].att

    # 3. Fallback: index match across all headless processes
    for i, e in enumerate(EmuProcessModel.EmuDatabase.emuNameList):
        if e.att == memuName and i < len(EmuProcessModel.EmuDatabase.headlessList):
            return EmuProcessModel.EmuDatabase.headlessList[i].att

    if EmuProcessModel.EmuDatabase.headlessList:
        return EmuProcessModel.EmuDatabase.headlessList[0].att
    return None


def getNameList():
    return [memu.att for memu in EmuProcessModel.EmuDatabase.emuNameList]


def connectToProcess(emuName):
    headlessPID = getHeadlessID(emuName)
    if not headlessPID:
        raise RuntimeError(f'Không tìm thấy tiến trình Headless cho {emuName}')
    return pymem.Pymem(headlessPID)


bytes_pattern_Search = b'\x20\x41\xCD\xCC\x4C\x3E......\x00\x00'
_PATTERN_PREFIX = b'\x20\x41\xCD\xCC\x4C\x3E'
_PATTERN_SUFFIX = b'\x00\x00'
_PATTERN_LENGTH = 14
offsetBalo = 238  # was 214 in the original LTFishing.exe; current game build shifted the struct by +24 bytes

_ReadProcessMemory = ctypes.windll.kernel32.ReadProcessMemory
_ReadProcessMemory.argtypes = [
    ctypes.c_void_p,
    ctypes.c_void_p,
    ctypes.c_void_p,
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_size_t),
]
_ReadProcessMemory.restype = ctypes.c_bool


def _scan_regions_chunked(handle, regions, buf_arr, mv) -> list[int]:
    chunk_size = len(buf_arr)
    overlap = _PATTERN_LENGTH
    bytes_read = ctypes.c_size_t(0)
    matches = []

    for reg_base, reg_size in regions:
        reg_end = reg_base + reg_size
        cur = reg_base
        while cur < reg_end:
            read_len = min(chunk_size, reg_end - cur)
            if _ReadProcessMemory(
                handle,
                ctypes.c_void_p(cur),
                buf_arr,
                read_len,
                ctypes.byref(bytes_read),
            ):
                n = bytes_read.value
                if n >= _PATTERN_LENGTH:
                    chunk_bytes = bytes(mv[:n])
                    pos = 0
                    limit = n - _PATTERN_LENGTH
                    while pos <= limit:
                        idx = chunk_bytes.find(_PATTERN_PREFIX, pos)
                        if idx == -1 or idx > limit:
                            break
                        if chunk_bytes[idx + 12 : idx + 14] == _PATTERN_SUFFIX:
                            matches.append(cur + idx + offsetBalo)
                        pos = idx + 1
            if cur + read_len >= reg_end:
                break
            cur += chunk_size - overlap

    return matches


def getBaloAddress(pm: pymem.Pymem):
    try:
        handle = pm.process_handle
        addr = 0
        max_addr = 0x7FFFFFFF0000
        primary_regions = []
        fallback_regions = []

        while addr < max_addr:
            try:
                mbi = pymem.memory.virtual_query(handle, addr)
            except Exception:
                break
            next_region = mbi.BaseAddress + mbi.RegionSize
            if next_region <= addr:
                break
            # MEM_COMMIT == 0x1000, readable & not PAGE_NOACCESS (0x01) and not PAGE_GUARD (0x100)
            if (
                mbi.State == 0x1000
                and (mbi.Protect & 0x100) == 0
                and (mbi.Protect & 0xFF) not in (0, 1)
            ):
                # Guest RAM in Ld9BoxHeadless / MEmuHeadless is mapped as RWX (0x40) or large RW (0x04)
                if mbi.Protect == 0x40:
                    primary_regions.append((mbi.BaseAddress, mbi.RegionSize))
                elif mbi.Protect == 0x04:
                    fallback_regions.append((mbi.BaseAddress, mbi.RegionSize))
            addr = next_region

        chunk_size = 64 * 1024 * 1024
        buf_arr = (ctypes.c_char * chunk_size)()
        mv = memoryview(buf_arr).cast('B')

        results = _scan_regions_chunked(handle, primary_regions, buf_arr, mv)
        if not results and fallback_regions:
            results = _scan_regions_chunked(handle, fallback_regions, buf_arr, mv)
        return results
    except Exception as e:
        print(f'getBaloAddress error: {type(e).__name__}: {e}')
        return []


def readValueInt(pm: pymem.Pymem, address):
    try:
        return pm.read_int(address)
    except Exception:
        return -1


def readValueByte(pm: pymem.Pymem, address):
    try:
        return pm.read_bytes(address, 1)[0]
    except Exception:
        return 0
