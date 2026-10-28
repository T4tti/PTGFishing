import math
import re
import time
import win32api
import win32con
import win32gui
import ProcessService


def _find_render_hwnd(parent_hwnd: int) -> int:
    if not parent_hwnd:
        return 0
    for cls_name in ('RenderWindow', 'subWin', None):
        child = win32gui.FindWindowEx(parent_hwnd, None, cls_name, 'TheRender')
        if child:
            return child
    child = win32gui.FindWindowEx(parent_hwnd, None, None, None)
    return child or parent_hwnd


class ClickService:
    DEFAULT_WINDOW_WIDTH = 1280
    DEFAULT_WINDOW_HEIGTH = 720

    OFFSET_TOP_MEMU = 32
    OFFSET_LEFT_MEMU = 1

    OFFSET_TOP_LD = 0
    OFFSET_LEFT_LD = 0

    INVENTORY_X = (150, 340, 540, 750, 940, 1150)
    INVENTORY_Y = (280, 520, 710)

    def __init__(self, namepg: str):
        matchRegex = re.search(r'^(.*)\s-\s(LD|MEMU)$', namepg) or re.search(r'(.*)\s-\s(.*)', namepg)
        window_title = matchRegex.group(1)
        self.EMULATOR_TYPE = matchRegex.group(2)

        entry = ProcessService.getEmulatorEntry(namepg)
        parent_hwnd = (entry.hwnd if entry and entry.hwnd else None) or win32gui.FindWindow(None, window_title)
        self.parent_hWnd = parent_hwnd
        self.hWnd = (
            (entry.renderHwnd if entry and entry.renderHwnd else None)
            or _find_render_hwnd(parent_hwnd)
        )
        self.winWidth, self.winHeight = self.getWindowSize()
        self.widthRatio, self.heightRatio = self.getWindowWidthHeightRatio()

    def getWindowSize(self):
        if not self.hWnd or not win32gui.IsWindow(self.hWnd):
            return self.DEFAULT_WINDOW_WIDTH, self.DEFAULT_WINDOW_HEIGTH
        # Prefer client rect of the render surface (exact game viewport without borders/toolbars)
        try:
            left, top, right, bot = win32gui.GetClientRect(self.hWnd)
            w, h = right - left, bot - top
            if w > 0 and h > 0:
                if self.EMULATOR_TYPE == 'MEMU' and self.hWnd == self.parent_hWnd:
                    return w - 39, h - 31
                return w, h
        except Exception:
            pass

        try:
            rect = win32gui.GetWindowRect(self.hWnd)
            w = rect[2] - rect[0]
            h = rect[3] - rect[1]
            if self.EMULATOR_TYPE == 'MEMU':
                return w - 39, h - 31
            return w, h
        except Exception:
            return self.DEFAULT_WINDOW_WIDTH, self.DEFAULT_WINDOW_HEIGTH

    def getWindowWidthHeightRatio(self):
        return (
            self.winWidth / self.DEFAULT_WINDOW_WIDTH,
            self.winHeight / self.DEFAULT_WINDOW_HEIGTH,
        )

    def _refreshMetricsIfNeeded(self):
        try:
            left, top, right, bot = win32gui.GetClientRect(self.hWnd)
            w, h = right - left, bot - top
            if w > 0 and h > 0 and (w != self.winWidth or h != self.winHeight):
                self.winWidth, self.winHeight = w, h
                self.widthRatio, self.heightRatio = self.getWindowWidthHeightRatio()
        except Exception:
            pass

    def click(self, x, y):
        self._refreshMetricsIfNeeded()
        newX = math.ceil(x * self.widthRatio)
        newY = math.ceil(y * self.heightRatio)

        if self.EMULATOR_TYPE == 'MEMU':
            lparam = win32api.MAKELONG(
                newX + self.OFFSET_LEFT_MEMU, newY + self.OFFSET_TOP_MEMU
            )
        else:
            lparam = win32api.MAKELONG(
                newX + self.OFFSET_LEFT_LD, newY + self.OFFSET_TOP_LD
            )

        win32gui.SendMessage(
            self.hWnd,
            win32con.WM_LBUTTONDOWN,
            win32con.MK_LBUTTON,
            lparam,
        )
        time.sleep(0.08)
        win32gui.SendMessage(
            self.hWnd,
            win32con.WM_LBUTTONUP,
            0,
            lparam,
        )

    def tapFishingButton(self):
        print('tapping fishing')
        self.click(1020, 440)

    def tapJumpButton(self):
        print('tapping jump')
        self.click(1130, 570)

    def tapStoreButton(self):
        print('tapping store fish')
        # Center của nút 'Bảo quản' (926, 610) trong độ phân giải 1280x720, tránh xa ô 'Thành viên Bán tức thì' (~719, 600)
        self.click(926, 610)

    def tapSellButton(self):
        # Đã loại bỏ bán cá tức thì, chuyển sang bảo quản
        self.tapStoreButton()

    def tapRepairRod(self):
        print('tapping repair')
        self.click(650, 540)
        time.sleep(1)
        self.click(650, 540)

    def tapOKSaleButton(self):
        pass

    def tapOKSellCrowned(self):
        pass

    def tapOKOpenCard(self):
        print('tapping OK')
        self.click(634, 616)

    def tapOpenCard(self):
        print('opening card')
        self.click(1030, 570)

    def tapOpenAllCard(self):
        print('opening all card')
        self.click(217, 659)

    def tapOpenBalo(self):
        print('opening balo')
        self.click(1223, 404)

    def tapCloseBalo(self):
        print('closing balo')
        self.click(1230, 60)

    def tapClosePopup(self):
        print('closing popup')
        self.click(650, 540)

    def tapInvertoryAt(self, position: int):
        if 1 <= position <= 18:
            col = (position - 1) % 6
            row = (position - 1) // 6
            print(f'tapping inventory slot {position} -> ({self.INVENTORY_X[col]}, {self.INVENTORY_Y[row]})')
            self.click(self.INVENTORY_X[col], self.INVENTORY_Y[row])
        else:
            print(f'invalid inventory slot {position}')
