import ctypes
from ctypes import windll
import math
import re
import time
import cv2
import numpy as np
from PIL import Image, ImageGrab
import win32gui
import win32ui
import ProcessService

try:
    import screen_brightness_control as sbc
except ImportError:
    sbc = None


class ImageServiceWin:
    FISH_POPUP_WHITE = np.array([255, 255, 255])
    FISH_ARRAY = np.array([230, 240, 248])
    WHITE_ARRAY = np.array([197, 224, 228])
    GREEN_ARRAY = np.array([103, 228, 163])
    BLUE_ARRAY = np.array([217, 198, 89])
    PURPLE_ARRAY = np.array([232, 147, 231])
    CROWN_ARRAY = np.array([22, 187, 243])
    IN_CLOSEABLE_SCREEN_ARRAY = np.array([243, 197, 65])
    BALO_ARRAY = np.array([66, 65, 228])

    COLOR_TOLERANCE = 5

    CROP_TOP_MEMU = 32
    CROP_BOT_MEMU = 1
    CROP_LEFT_MEMU = 1
    CROP_RIGHT_MEMU = 40

    CROP_TOP_LD = 34
    CROP_BOT_LD = 1
    CROP_LEFT_LD = 0
    CROP_RIGHT_LD = 0

    DEFAULT_WINDOW_WIDTH = 1280
    DEFAULT_WINDOW_HEIGTH = 720

    brightnessValue = 100

    def __init__(self, namepg: str):
        matchRegex = re.search(r'^(.*)\s-\s(LD|MEMU)$', namepg) or re.search(r'(.*)\s-\s(.*)', namepg)
        window_title = matchRegex.group(1)
        self.IMG_PATH = window_title + '.png'
        self.EMULATOR_TYPE = matchRegex.group(2)

        entry = ProcessService.getEmulatorEntry(namepg)
        self.hwnd = (entry.hwnd if entry and entry.hwnd else None) or win32gui.FindWindow(None, window_title)
        self.render_hwnd = (
            (entry.renderHwnd if entry and entry.renderHwnd else None)
            or win32gui.FindWindowEx(self.hwnd, None, 'RenderWindow', 'TheRender')
            or win32gui.FindWindowEx(self.hwnd, None, None, 'TheRender')
        )
        self.scaleRate = self.getWindowScale()
        self.winWidth, self.winHeight = self.getWindowSize()
        self.widthRatio, self.heightRatio = self.getWindowWidthHeightRatio()
        self.getLDPlayerCropOffset()
        self.currentImg = None

    def getLDPlayerCropOffset(self):
        self.CROP_TOP_LD = int(34 / self.scaleRate)
        self.CROP_BOT_LD = int(1 / self.scaleRate)
        self.CROP_LEFT_LD = 0
        self.CROP_RIGHT_LD = 0

    def getWindowScale(self):
        try:
            scale = ctypes.windll.shcore.GetScaleFactorForDevice(0) / 100
            return scale if scale > 0 else 1.0
        except Exception:
            return 1.0

    def getWindowSize(self):
        if self.render_hwnd and win32gui.IsWindow(self.render_hwnd):
            left, top, right, bot = win32gui.GetWindowRect(self.render_hwnd)
            if right - left > 0 and bot - top > 0:
                return right - left, bot - top

        if not self.hwnd or not win32gui.IsWindow(self.hwnd):
            return self.DEFAULT_WINDOW_WIDTH, self.DEFAULT_WINDOW_HEIGTH

        rect = win32gui.GetWindowRect(self.hwnd)
        w = rect[2] - rect[0]
        h = rect[3] - rect[1]
        if self.EMULATOR_TYPE == 'MEMU':
            return w - 41, h - 33
        if self.EMULATOR_TYPE == 'LD':
            return w - int(38 / self.scaleRate), h - int(34 / self.scaleRate)
        return w, h

    def getWindowWidthHeightRatio(self):
        return (
            self.winWidth / self.DEFAULT_WINDOW_WIDTH,
            self.winHeight / self.DEFAULT_WINDOW_HEIGTH,
        )

    @staticmethod
    def turnScreenOff():
        if sbc is not None:
            try:
                ImageServiceWin.brightnessValue = sbc.get_brightness()[0]
                sbc.set_brightness(0)
            except Exception:
                pass
        ctypes.windll.user32.LockWorkStation()

    @staticmethod
    def turnScreenOn():
        if sbc is not None:
            try:
                sbc.set_brightness(ImageServiceWin.brightnessValue)
            except Exception:
                pass

    @staticmethod
    def isScreenCapturable():
        try:
            ImageGrab.grab()
            return True
        except OSError:
            return False

    def captureScreen(self):
        left, top, right, bot = win32gui.GetWindowRect(self.hwnd)
        w = math.ceil((right - left) * self.scaleRate)
        h = math.ceil((bot - top) * self.scaleRate)

        hwndDC = win32gui.GetWindowDC(self.hwnd)
        mfcDC = win32ui.CreateDCFromHandle(hwndDC)
        saveDC = mfcDC.CreateCompatibleDC()
        saveBitMap = win32ui.CreateBitmap()

        try:
            saveBitMap.CreateCompatibleBitmap(mfcDC, w, h)
            saveDC.SelectObject(saveBitMap)

            result = windll.user32.PrintWindow(self.hwnd, saveDC.GetSafeHdc(), 2)
            bmpinfo = saveBitMap.GetInfo()
            bmpstr = saveBitMap.GetBitmapBits(True)

            # Dynamically crop to the exact TheRender viewport if available
            if self.render_hwnd and win32gui.IsWindow(self.render_hwnd):
                r_left, r_top, r_right, r_bot = win32gui.GetWindowRect(self.render_hwnd)
                crop_left = max(0, int(round((r_left - left) * self.scaleRate)))
                crop_top = max(0, int(round((r_top - top) * self.scaleRate)))
                crop_right = min(bmpinfo['bmWidth'], int(round((r_right - left) * self.scaleRate)))
                crop_bot = min(bmpinfo['bmHeight'], int(round((r_bot - top) * self.scaleRate)))
                self.winWidth = max(1, r_right - r_left)
                self.winHeight = max(1, r_bot - r_top)
                self.widthRatio, self.heightRatio = self.getWindowWidthHeightRatio()
            elif self.EMULATOR_TYPE == 'MEMU':
                crop_left = int(round(self.CROP_LEFT_MEMU * self.scaleRate))
                crop_top = int(round(self.CROP_TOP_MEMU * self.scaleRate))
                crop_right = int(round((self.winWidth + self.CROP_LEFT_MEMU) * self.scaleRate))
                crop_bot = int(round((self.winHeight + self.CROP_TOP_MEMU) * self.scaleRate))
            else:
                crop_left = int(round(self.CROP_LEFT_LD * self.scaleRate))
                crop_top = int(round(self.CROP_TOP_LD * self.scaleRate))
                crop_right = int(round((self.winWidth + self.CROP_LEFT_LD) * self.scaleRate))
                crop_bot = int(round((self.winHeight + self.CROP_TOP_LD) * self.scaleRate))
        finally:
            win32gui.DeleteObject(saveBitMap.GetHandle())
            saveDC.DeleteDC()
            mfcDC.DeleteDC()
            win32gui.ReleaseDC(self.hwnd, hwndDC)

        if result == 1:
            # ponytail: zero-copy view of GDI BGRX directly to BGR numpy array
            arr = np.frombuffer(bmpstr, dtype=np.uint8).reshape((bmpinfo['bmHeight'], bmpinfo['bmWidth'], 4))
            self.currentImg = np.ascontiguousarray(arr[crop_top:crop_bot, crop_left:crop_right, :3])
        time.sleep(0.15)

    def cropImg(self, x, y, w, h, imgPath=None):
        if self.currentImg is None:
            if imgPath:
                self.currentImg = cv2.imread(imgPath)
            if self.currentImg is None:
                self.captureScreen()

        img = self.currentImg
        img_h, img_w = img.shape[:2]
        scale_x = img_w / self.DEFAULT_WINDOW_WIDTH
        scale_y = img_h / self.DEFAULT_WINDOW_HEIGTH

        newX = min(max(0, math.ceil(x * scale_x)), img_w - 1)
        newY = min(max(0, math.ceil(y * scale_y)), img_h - 1)
        newW = max(1, math.ceil(w * scale_x))
        newH = max(1, math.ceil(h * scale_y))
        return img[newY : newY + newH, newX : newX + newW]

    @classmethod
    def _colorMatch(cls, pixel, target, tol=None) -> bool:
        if np.array_equal(target, pixel):
            return True
        tolerance = cls.COLOR_TOLERANCE if tol is None else tol
        return bool(np.all(np.abs(pixel.astype(np.int16) - target.astype(np.int16)) <= tolerance))

    def findImg(self, img, imgChild):
        result = cv2.matchTemplate(img, imgChild, cv2.TM_CCOEFF_NORMED)
        return np.any(result == 1)

    def isPopupFish(self):
        img = self.cropImg(1200, 170, 9, 9, self.IMG_PATH)
        for i in range(len(img[0])):
            if not self._colorMatch(img[0][i], self.FISH_POPUP_WHITE):
                return False
        return True

    def getFishCrownImg(self):
        return self.cropImg(1032, 152, 9, 9, self.IMG_PATH)

    def getFishBackgroundImg(self):
        return self.cropImg(1024, 262, 9, 9, self.IMG_PATH)

    def getResultScreenImg(self):
        return self.cropImg(680, 603, 9, 9, self.IMG_PATH)

    def isWhiteType(self, img):
        return self._colorMatch(img[0][0], self.WHITE_ARRAY)

    def isGreenType(self, img):
        return self._colorMatch(img[0][0], self.GREEN_ARRAY)

    def isBlueType(self, img):
        return self._colorMatch(img[0][0], self.BLUE_ARRAY)

    def isPurpleType(self, img):
        return self._colorMatch(img[0][0], self.PURPLE_ARRAY)

    def isVvipType(self, img):
        first = img[0][0]
        for i in range(len(img[0])):
            if not np.array_equal(first, img[0][i]):
                print(img)
                return True
        return False

    def isCrowned(self, img):
        if self.CROWN_ARRAY in img:
            return True
        diff = np.abs(img.astype(np.int16) - self.CROWN_ARRAY.astype(np.int16))
        return bool(np.any(np.all(diff <= self.COLOR_TOLERANCE, axis=-1)))

    def isInCloseable(self, img):
        return self._colorMatch(img[0][0], self.IN_CLOSEABLE_SCREEN_ARRAY)

    def isPopupAppear(self):
        pixel = self.cropImg(580, 545, 1, 1, self.IMG_PATH)[0][0]
        if not self._colorMatch(pixel, self.IN_CLOSEABLE_SCREEN_ARRAY):
            return False
        print('popup appear')
        return True

    def isTrash(self):
        pixel = self.cropImg(1064, 434, 1, 1, self.IMG_PATH)[0][0]
        return not self._colorMatch(pixel, self.FISH_ARRAY)

    def isCard(self):
        leftSide = self.cropImg(950, 560, 9, 9, self.IMG_PATH)
        rightSide = self.cropImg(1105, 560, 9, 9, self.IMG_PATH)
        return (
            self._colorMatch(leftSide[0][0], self.IN_CLOSEABLE_SCREEN_ARRAY)
            and self._colorMatch(rightSide[0][0], self.IN_CLOSEABLE_SCREEN_ARRAY)
        )

    def isOpenningCard(self):
        pixel = self.cropImg(217, 659, 1, 1, self.IMG_PATH)[0][0]
        return not self._colorMatch(pixel, self.IN_CLOSEABLE_SCREEN_ARRAY)

    def isBaloAppear(self):
        pixel = self.cropImg(1213, 390, 9, 9, self.IMG_PATH)[0][0]
        if not self._colorMatch(pixel, self.BALO_ARRAY):
            return False
        print('found balo')
        return True
