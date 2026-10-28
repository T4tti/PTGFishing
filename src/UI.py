from tkinter import *
import tkinter as tk
from tkinter import ttk
import time
import math
import pickle
import psutil, os, sys
from ClickService import ClickService
from EmuProcessModel import EmuDatabase
import ProcessService
from FishingService import FishingService
import threading
from ImageServiceWin import ImageServiceWin
import webbrowser
import applicationProperties as appProp
import subprocess

BASE_DIR = os.path.dirname(sys.executable) if getattr(sys, 'frozen', False) else os.path.dirname(os.path.abspath(__file__))
ICON_PATH = os.path.join(BASE_DIR, 'assets', 'icons8-shark-lineal-color-96.ico')
SETTINGS_PATH = os.path.join(BASE_DIR, 'LETONG')


class UI:
    BG_COLOR = '#efa7b5'
    BG_WHITE = '#FFFFFF'
    BG_GREEN = '#a8e464'
    BG_BLUE = '#60c4dc'
    BG_PURPLE = '#e894ec'
    BG_VVIP = '#bdb9fe'
    BG_BIG = '#FFD700'
    FG_COLOR = '#000000'
    DELAY = 0.3
    DELAY_LONGER = 0.6

    def __init__(self):
        ProcessService.getMEmuProcess()
        self.process = None
        self.memuWindowName = None
        self.popup = False
        self.fishing = False

        self.ckSellFish = False
        self.ckKeepWhite = False
        self.ckKeepGreen = False
        self.ckKeepBlue = False
        self.ckKeepPurple = False
        self.ckKeepVvip = False
        self.ckKeepBigFish = False
        self.ckKeepWhiteCrowned = False
        self.ckKeepGreenCrowned = False
        self.ckKeepBlueCrowned = False
        self.ckKeepPurpleCrowned = False
        self.ckKeepVvipCrowned = False
        self.ckKeepBigFishCrowned = False
        self.lastRodPosition = 0

        self.onlineTime = 0
        self.successCount = 0
        self.failCount = 0
        self.whiteCount = 0
        self.greenCount = 0
        self.blueCount = 0
        self.purpleCount = 0
        self.vvipCount = 0
        self.bigCount = 0

        self.imageService = None
        self.fishingService = None
        self.clickService = None

        self.isScreenLocked = False
        self.isBusy = False
        self.loadSettings()

    def loadSettings(self):
        try:
            with open(SETTINGS_PATH, 'rb') as f:
                data = pickle.load(f)
                data = data.split()
                self.ckSellFish = False
                self.lastRodPosition = int(data[13]) - 1 if len(data) > 13 else 0
        except:
            return

    def storeSettings(self):
        with open(SETTINGS_PATH, 'wb') as f:
            data = f"""0
            0
            0
            0
            0
            0
            0
            0
            0
            0
            0
            0
            0
            {int(self.rodPosition.get())}"""
            pickle.dump(data, f)

    def UI(self):
        self.ControlWindow = tk.Tk()
        self.ControlWindow.resizable(FALSE, FALSE)
        self.ControlWindow.iconbitmap(ICON_PATH)
        self.ControlWindow.title('LT Fishing')
        self.ControlWindow.geometry('470x490')
        self.ControlWindow.configure(bg=self.BG_COLOR)

        self.popup = False

        layoutFrame = tk.Frame(self.ControlWindow, bg=self.BG_COLOR)
        frame = tk.Frame(layoutFrame, bg=self.BG_COLOR)
        mainFrame = tk.Frame(layoutFrame, bg=self.BG_COLOR)
        infoFrame = tk.Frame(layoutFrame, bg=self.BG_COLOR)

        ttk.Style().configure(
            'W.TButton',
            font=('Comic Sans MS', 12, 'bold'),
            foreground=self.FG_COLOR
        )
        ttk.Style().map(
            'Custom.TCombobox',
            selectforeground=[('readonly', self.FG_COLOR)],
            foreground=[('readonly', self.FG_COLOR)]
        )

        Welcome = tk.Label(
            frame,
            text='CREATED BY LE TONG',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 17, 'bold')
        )
        Welcome.grid(row=0, column=0, columnspan=4, sticky='news', pady=(0, 20))

        self.refreshEmuBut = ttk.Button(
            frame,
            text='Làm mới',
            style='W.TButton',
            command=self.refresh,
            width=13
        )
        self.refreshEmuBut.grid(column=0, row=1)

        self.emuchoosen = ttk.Combobox(
            frame,
            width=12,
            state='readonly',
            style='Custom.TCombobox',
            font=('Comic Sans MS', 12, 'bold'),
            postcommand=self.updateEmuList
        )
        self.emuchoosen.grid(column=1, row=1, columnspan=2)
        self.emuchoosen.option_add('*TCombobox*Listbox.foreground', '#FF69B4')
        self.emuchoosen.option_add('*TCombobox*Listbox.font', ('Comic Sans MS', 12, 'bold'))
        self.updateEmuList()
        if self.emuchoosen['values']:
            self.emuchoosen.current(0)

        self.connectEmuBut = ttk.Button(
            frame,
            text='Kết nối',
            style='W.TButton',
            command=lambda: threading.Thread(target=self.onConnect).start(),
            width=13
        )
        self.connectEmuBut.grid(column=3, row=1)

        self.startBut = ttk.Button(
            frame,
            text='Bắt đầu',
            style='W.TButton',
            command=lambda: threading.Thread(target=self.onStart).start(),
            width=13
        )
        self.startBut.grid(column=0, row=3)

        self.optionBut = ttk.Button(
            frame,
            text='Tùy chọn',
            style='W.TButton',
            command=self.onOption,
            state=DISABLED,
            width=13
        )
        self.optionBut.grid(column=1, columnspan=2, row=3)

        stopBut = ttk.Button(
            frame,
            text='Tạm dừng',
            style='W.TButton',
            command=self.onStop,
            width=13
        )
        stopBut.grid(column=3, row=3)

        rodPositionLabel = tk.Label(
            frame,
            text='Vị trí cần',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 12, 'bold')
        )
        rodPositionLabel.grid(column=0, row=4, sticky='news')

        self.rodPosition = ttk.Combobox(
            frame,
            width=12,
            state='readonly',
            style='Custom.TCombobox',
            font=('Comic Sans MS', 12, 'bold')
        )
        self.rodPosition.grid(column=1, columnspan=2, row=4)
        self.rodPosition.option_add('*TCombobox*Listbox.foreground', '#FF69B4')
        self.rodPosition.option_add('*TCombobox*Listbox.font', ('Comic Sans MS', 12, 'bold'))
        self.rodPosition['values'] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18]
        self.rodPosition.current(self.lastRodPosition)

        resetTimerButton = ttk.Button(
            frame,
            text='Đặt lại',
            style='W.TButton',
            command=self.resetTimer,
            width=13
        )
        resetTimerButton.grid(column=0, row=5)

        self.offScreenButton = ttk.Button(
            frame,
            text='Khóa máy',
            style='W.TButton',
            command=self.turnScreenOff,
            width=13
        )
        self.offScreenButton.grid(column=1, row=5)

        self.shutdownOptionButton = ttk.Button(
            frame,
            text='Tắt máy',
            style='W.TButton',
            command=self.onShutdownOption,
            width=13
        )
        self.shutdownOptionButton.grid(column=3, row=5)

        self.fbLinkButton = ttk.Button(
            frame,
            text='Báo lỗi',
            style='W.TButton',
            command=self.openFacebookSupportLink,
            width=13
        )
        self.fbLinkButton.grid(column=0, row=6)

        self.threadTimer = None

        self.timer = tk.Label(
            mainFrame,
            text='00:00:00',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 12, 'bold')
        )
        self.timer.grid(column=0, columnspan=4, row=0, sticky='w', pady=(20, 0))

        self.successCounter = tk.Label(
            mainFrame,
            text=f'Thành công  {str(self.successCount)}',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 12, 'bold')
        )
        self.successCounter.grid(column=0, columnspan=5, row=1, sticky='w', pady=(0, 20))

        self.failCounter = tk.Label(
            mainFrame,
            text=f'Thất bại  {str(self.failCount)}',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 12, 'bold')
        )
        self.failCounter.grid(column=1, columnspan=5, row=1, sticky='w', padx=(180, 0), pady=(0, 20))

        self.whiteCounter = tk.Label(
            mainFrame,
            text=self.whiteCount,
            bg=self.BG_WHITE,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 9),
            width=7
        )
        self.whiteCounter.grid(column=0, row=3, sticky='news', padx=2)

        self.greenCounter = tk.Label(
            mainFrame,
            text=self.greenCount,
            bg=self.BG_GREEN,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 9),
            width=7
        )
        self.greenCounter.grid(column=1, row=3, sticky='news', padx=2)

        self.blueCounter = tk.Label(
            mainFrame,
            text=self.blueCount,
            bg=self.BG_BLUE,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 9),
            width=7
        )
        self.blueCounter.grid(column=2, row=3, sticky='news', padx=2)

        self.purpleCounter = tk.Label(
            mainFrame,
            text=self.purpleCount,
            bg=self.BG_PURPLE,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 9),
            width=7
        )
        self.purpleCounter.grid(column=3, row=3, sticky='news', padx=2)

        self.vvipCounter = tk.Label(
            mainFrame,
            text=self.vvipCount,
            bg=self.BG_VVIP,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 9),
            width=7
        )
        self.vvipCounter.grid(column=4, row=3, sticky='news', padx=2)

        self.bigCounter = tk.Label(
            mainFrame,
            text=self.bigCount,
            bg=self.BG_BIG,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 9),
            width=7
        )
        self.bigCounter.grid(column=5, row=3, sticky='news', padx=2)

        self.connectionInfo = tk.Label(
            infoFrame,
            text='Đang chờ...',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Arial', 9)
        )
        self.connectionInfo.grid(column=0, row=0, sticky='w')

        self.fishInfo = tk.Label(
            infoFrame,
            text='Đang chờ...',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Arial', 9)
        )
        self.fishInfo.grid(column=0, row=1, sticky='w')

        frame.grid(row=0, column=0, pady=10)
        mainFrame.grid(row=1, column=0, padx=20)
        infoFrame.grid(row=2, column=0, columnspan=2, sticky='w', padx=30, pady=(30, 0))
        layoutFrame.pack()

        self.ControlWindow.protocol('WM_DELETE_WINDOW', self.onDestroy)
        self.ControlWindow.mainloop()

    def openFacebookSupportLink(self):
        webbrowser.open(appProp.FACEBOOK_SUPPORT_URL)

    def onShutdownOption(self):
        self.disablePopupButton()
        self.showShutdownOption()

    def showShutdownOption(self):
        self.popup = True
        self.shutdownOptionWindow = tk.Toplevel(self.ControlWindow)
        self.shutdownOptionWindow.resizable(FALSE, FALSE)
        self.shutdownOptionWindow.iconbitmap(ICON_PATH)
        self.shutdownOptionWindow.title('Shutdown Option')
        self.shutdownOptionWindow.geometry('310x300')
        self.shutdownOptionWindow.configure(bg=self.BG_COLOR)

        layoutFrame = tk.Frame(self.shutdownOptionWindow, bg=self.BG_COLOR)
        frame = tk.Frame(layoutFrame, bg=self.BG_COLOR)
        buttonFrame = tk.Frame(layoutFrame, bg=self.BG_COLOR)

        shutdownOptionLabel = tk.Label(
            frame,
            text='Tắt máy sau',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 17, 'bold')
        )
        shutdownOptionLabel.grid(column=0, row=0, sticky='news', pady=(0, 20), columnspan=2)

        varHourToShutdown = IntVar()
        hourLabel = tk.Label(
            frame,
            text='Giờ',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 17, 'bold')
        )
        hourLabel.grid(column=0, row=1, sticky='news')
        hourToShutdown = tk.Entry(frame, width=10, font=('Arial', 14), textvariable=varHourToShutdown)
        hourToShutdown.grid(column=1, row=1, sticky=W, padx=(20, 0))

        varMinuteToShutdown = IntVar()
        minuteLabel = tk.Label(
            frame,
            text='Phút',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 17, 'bold')
        )
        minuteLabel.grid(column=0, row=2, sticky='news')
        minuteToShutdown = tk.Entry(frame, width=10, font=('Arial', 14), textvariable=varMinuteToShutdown)
        minuteToShutdown.grid(column=1, row=2, sticky=W, padx=(20, 0))

        varSecondToShutdown = IntVar()
        secondLabel = tk.Label(
            frame,
            text='Giây',
            bg=self.BG_COLOR,
            fg=self.FG_COLOR,
            font=('Comic Sans MS', 17, 'bold')
        )
        secondLabel.grid(column=0, row=3, sticky='news')
        secondToShutdown = tk.Entry(frame, width=10, font=('Arial', 14), textvariable=varSecondToShutdown)
        secondToShutdown.grid(column=1, row=3, sticky=W, padx=(20, 0))

        confirmShutdownButton = ttk.Button(
            buttonFrame,
            text='Xác nhận',
            style='W.TButton',
            command=lambda: self.confirmShutdown(
                varHourToShutdown.get() * 3600 + varMinuteToShutdown.get() * 60 + varSecondToShutdown.get()
            )
        )
        confirmShutdownButton.grid(column=0, row=0, sticky=W, pady=20, padx=7)

        removeShutdownButton = ttk.Button(
            buttonFrame,
            text='Xóa hẹn giờ',
            style='W.TButton',
            command=self.removeShutdown
        )
        removeShutdownButton.grid(column=1, row=0, sticky=W, pady=20, padx=7)

        frame.grid(row=0, column=0, pady=10)
        buttonFrame.grid(row=1, column=0, padx=20)
        layoutFrame.pack()

        self.shutdownOptionWindow.protocol('WM_DELETE_WINDOW', self.closeShutdownOption)
        self.shutdownOptionWindow.grab_set()
        self.shutdownOptionWindow.mainloop()

    def confirmShutdown(self, timeToDown):
        subprocess.run(['shutdown', '-s', '-t', str(timeToDown)])

    def removeShutdown(self):
        subprocess.run(['shutdown', '-a'])

    def closeShutdownOption(self):
        self.popup = False
        self.enablePopupButton()
        self.shutdownOptionWindow.destroy()

    def turnScreenOff(self):
        self.isScreenLocked = True
        ImageServiceWin.turnScreenOff()
        time.sleep(1)
        threadScreen = threading.Thread(target=self.bindTurnScreenOn)
        threadScreen.daemon = True
        threadScreen.start()

    def bindTurnScreenOn(self):
        while self.isScreenLocked:
            if ProcessService.isDeviceLocked() and not ImageServiceWin.isScreenCapturable():
                self.isScreenLocked = False
                ImageServiceWin.turnScreenOn()
                return
            if not ProcessService.isDeviceLocked():
                self.isScreenLocked = False
                ImageServiceWin.turnScreenOn()
                return
            time.sleep(0.5)

    def startTimer(self):
        self.threadTimer = threading.Thread(target=self.updateTimer)
        self.threadTimer.daemon = True
        self.threadTimer.start()

    def updateTimer(self):
        if not self.fishing:
            return
        self.onlineTime += 1
        self.timer.config(text=self.formatOnlineTime())
        self.ControlWindow.after(1000, self.updateTimer)

    def formatOnlineTime(self):
        hours = math.floor(self.onlineTime / 3600)
        minutes = math.floor(self.onlineTime / 60) % 60
        seconds = self.onlineTime % 60
        if hours < 10:
            return f'{str(hours).zfill(2)}:{str(minutes).zfill(2)}:{str(seconds).zfill(2)}'
        return f'{str(hours)}:{str(minutes).zfill(2)}:{str(seconds).zfill(2)}'

    def resetTimer(self):
        self.onlineTime = 0
        self.successCount = 0
        self.failCount = 0
        self.whiteCount = 0
        self.greenCount = 0
        self.blueCount = 0
        self.purpleCount = 0
        self.vvipCount = 0
        self.bigCount = 0
        self.timer.config(text='00:00:00')
        self.refreshCounter()

    def updateEmuList(self):
        self.emuchoosen['values'] = ProcessService.getNameList()

    def refresh(self):
        self.fishing = False
        self.isBusy = False
        self.emuchoosen.set('')
        EmuDatabase.clearMEmuList()
        ProcessService.getMEmuProcess()
        self.updateEmuList()
        if self.emuchoosen['values']:
            self.emuchoosen.current(0)

        self.process = None
        self.memuWindowName = None
        self.imageService = None
        self.fishingService = None
        self.clickService = None

        self.connectionInfo.config(text='Đang chờ...')
        self.fishInfo.config(text='Đang chờ...')

    def onConnect(self):
        if self.isBusy or self.fishing:
            return
        self.isBusy = True
        self.disableBut()
        self.connectionInfo.config(text='Đang tìm game...')
        try:
            selected_emu = self.emuchoosen.get()
            if not selected_emu:
                self.updateEmuList()
                if self.emuchoosen['values']:
                    self.emuchoosen.current(0)
                    selected_emu = self.emuchoosen.get()
            if not selected_emu:
                self.connectionInfo.config(text='Hãy mở giả lập LDPlayer/MEmu')
                return

            self.process = ProcessService.connectToProcess(selected_emu)
            self.memuWindowName = selected_emu
            self.connectionInfo.config(text=f'Đã tìm thấy game tại PID {self.process.process_id}')
            self.imageService = ImageServiceWin(self.memuWindowName)
            self.clickService = ClickService(self.memuWindowName)
        except Exception as e:
            print(f'onConnect error: {e}')
            self.connectionInfo.config(text='Hãy mở game')
        finally:
            self.isBusy = False
            self.enableBut()

    def onGetData(self):
        try:
            if not self.fishingService:
                if self.getData() == 0:
                    self.enableBut()
                    return 0
                return 1
            time.sleep(self.DELAY)
            return 1
        except Exception:
            self.enableBut()
            return 0

    def _waitBaloValue(self, addrs, value, timeout=3.0):
        """Poll candidate addresses until at least one equals `value` (bag animation is async)."""
        end = time.time() + timeout
        hit = []
        while time.time() < end:
            hit = [a for a in addrs if ProcessService.readValueInt(self.process, a) == value]
            if hit:
                time.sleep(0.2)  # let mirrored copies catch up
                return [a for a in addrs if ProcessService.readValueInt(self.process, a) == value]
            time.sleep(0.1)
        return hit

    def getData(self):
        if not self.process:
            self.fishInfo.config(text='Bạn chưa chọn giả lập !')
            return 0
        try:
            self.fishInfo.config(text='Đang lấy dữ liệu cá...')
            self.imageService.captureScreen()
            if self.imageService.isBaloAppear():
                self.clickService.tapOpenBalo()
                time.sleep(self.DELAY_LONGER)
            else:
                self.fishInfo.config(text='Hãy mở màn hình chứa chấm than !')
                return 0

            allBaloCandidates = ProcessService.getBaloAddress(self.process)
            print(f'balo candidates: {len(allBaloCandidates)}')
            baloAddress = self._waitBaloValue(allBaloCandidates, 300)
            print('open ->', [hex(a) for a in baloAddress])

            # Disambiguate: keep only addresses that follow open(300) / close(0) toggles
            rounds = 0
            while len(baloAddress) > 1 and rounds < 3:
                rounds += 1
                self.clickService.tapCloseBalo()
                closed = self._waitBaloValue(baloAddress, 0)
                print(f'round {rounds} close ->', [hex(a) for a in closed])
                if not closed:
                    break
                self.clickService.tapOpenBalo()
                opened = self._waitBaloValue(closed, 300)
                print(f'round {rounds} open ->', [hex(a) for a in opened])
                if not opened:
                    baloAddress = closed
                    break
                baloAddress = opened

            if len(baloAddress) == 0:
                self.fishInfo.config(text='Lấy dữ liệu cá thất bại !')
                print('that bai')
                self.clickService.tapCloseBalo()
                return 0
            if len(baloAddress) > 1:
                # Remaining addresses mirror the same state; any of them is usable
                print(f'{len(baloAddress)} mirrored addresses, using first')

            self.fishingService = FishingService(baloAddress[0], self.process)

            # Make sure the bag is really open (memory says 300) before tapping the rod slot
            if self.fishingService.getBaloState() != 300:
                self.clickService.tapOpenBalo()
                self._waitBaloValue([baloAddress[0]], 300)
            time.sleep(self.DELAY_LONGER)  # let the open animation finish

            rodPos = int(self.rodPosition.get())
            print(f'rod value = {ProcessService.readValueInt(self.process, baloAddress[0] + FishingService.offsetRod)}')
            if self.fishingService.isNotHoldingRod():
                for _ in range(2):
                    self.clickService.tapInvertoryAt(rodPos)
                    time.sleep(self.DELAY_LONGER)
                    if not self.fishingService.isNotHoldingRod():
                        break
                if self.fishingService.isNotHoldingRod():
                    self.fishInfo.config(text=f'Không chọn được cần câu ở ô {rodPos} !')
                    self.clickService.tapCloseBalo()
                    return 0
            elif self.fishingService.getBaloState() == 300:
                self.clickService.tapCloseBalo()

            time.sleep(self.DELAY)
            self.fishInfo.config(text='Lấy dữ liệu cá thành công !')
            return 1
        except Exception as e:
            print(e)
            self.fishInfo.config(text='Lấy dữ liệu cá thất bại !')
            self.clickService.tapCloseBalo()
            return 0

    def enableBut(self):
        self.refreshEmuBut.config(state=NORMAL)
        self.connectEmuBut.config(state=NORMAL)
        self.startBut.config(state=NORMAL)
        self.emuchoosen.config(state='readonly')

    def disableBut(self):
        self.refreshEmuBut.config(state=DISABLED)
        self.connectEmuBut.config(state=DISABLED)
        self.startBut.config(state=DISABLED)
        self.emuchoosen.config(state=DISABLED)

    def onStart(self):
        if self.isBusy or self.fishing:
            return
        self.isBusy = True
        self.disableBut()

        if self.onGetData() == 0 or self.fishing:
            self.isBusy = False
            self.enableBut()
            return

        if self.process is None or self.memuWindowName is None or self.imageService is None:
            self.isBusy = False
            self.enableBut()
            return

        print('starting')
        try:
            previousState = self.fishingService.getFishState()
            isBigFish = False
            self.fishing = True
            failedCount = 0
            self.startTimer()

            while self.fishing:
                state = self.fishingService.getFishState()

                match state:
                    case 0:
                        if failedCount == 3:
                            self.solveProblem()
                        elif failedCount == 5:
                            self.fishInfo.config(text='Lỗi thả cần 5 lần')
                            self.onStop()
                            return
                        if previousState == 9:
                            self.successCount += 1
                            self.refreshCounter()
                        elif previousState == 8 or previousState == 12:
                            self.failCount += 1
                            self.refreshCounter()
                        time.sleep(self.DELAY)
                        self.fishInfo.config(text='Đang rảnh')
                        self.clickService.tapFishingButton()
                        time.sleep(1)
                        previousState = 0
                        failedCount += 1
                    case 1:
                        self.fishInfo.config(text='Đang thả cần câu')
                    case 3:
                        self.fishInfo.config(text='Đã thả cần câu')
                        failedCount = 0
                        isBigFish = False
                    case 4:
                        self.fishInfo.config(text='Cá xuất hiện')
                    case 5:
                        self.fishInfo.config(text='Cá cắn')
                        self.clickService.tapJumpButton()
                        time.sleep(self.DELAY)
                    case 6:
                        self.fishInfo.config(text='Đang kéo cá')
                    case 7:
                        self.fishInfo.config(text='Cá bay lên')
                    case 8:
                        previousState = 8
                        self.fishInfo.config(text='Câu thất bại')
                    case 9:
                        if previousState == 9:
                            self.imageService.captureScreen()
                            if self.imageService.isCard():
                                self.clickService.tapOpenCard()
                                time.sleep(self.DELAY)
                            elif self.imageService.isInCloseable(self.imageService.getResultScreenImg()):
                                self.clickService.tapOKOpenCard()
                                time.sleep(self.DELAY)
                            elif self.imageService.isPopupFish():
                                self.clickService.tapStoreButton()
                                time.sleep(self.DELAY)
                            elif self.imageService.isOpenningCard():
                                self.clickService.tapOpenAllCard()
                                time.sleep(self.DELAY)
                            elif self.imageService.isPopupAppear():
                                self.clickService.tapClosePopup()
                                time.sleep(self.DELAY)
                        else:
                            self.fishInfo.config(text='Câu thành công')
                            self.storeFish(self.imageService, isBigFish)
                            time.sleep(self.DELAY)
                        previousState = 9
                    case 11:
                        time.sleep(self.DELAY_LONGER)
                        self.fishInfo.config(text='Cần hỏng')
                        self.clickService.tapRepairRod()
                        time.sleep(self.DELAY_LONGER)
                    case 12:
                        previousState = 12
                        self.fishInfo.config(text='Đứt dây')
                    case 15:
                        if previousState != 15:
                            self.fishInfo.config(text='Cá vip cắn')
                            self.clickService.tapJumpButton()
                            previousState = 15
                    case 16:
                        self.fishInfo.config(text='Đang câu cá vip')
                    case 17:
                        self.fishInfo.config(text='Cá vip đang lướt')
                        self.clickService.tapJumpButton()
                        isBigFish = True
                        time.sleep(self.DELAY)
                    case 18:
                        self.fishInfo.config(text='Đang kéo cá vip')
                    case 20:
                        self.fishInfo.config(text='Cá vip vào balo')
                        isBigFish = True
                        time.sleep(5)
                    case 24:
                        self.fishInfo.config(text='Cá choáng')
                        self.clickService.tapJumpButton()
                    case 25:
                        self.fishInfo.config(text='Cá hết choáng')

                time.sleep(0.04)  # ponytail: 25Hz poll caps idle state-check CPU at ~0.5%

            self.isBusy = False
            self.fishInfo.config(text='Tạm dừng')
        except Exception as e:
            print('start exception')
            if hasattr(e, 'message'):
                print(e.message)
            else:
                print(e)
            self.onStop()

    def storeFish(self, imageService, isBigFish):
        time.sleep(self.DELAY_LONGER)
        imageService.captureScreen()

        wait_start = time.time()
        while self.fishing and not imageService.isPopupFish():
            if time.time() - wait_start > 5:
                self.clickService.tapStoreButton()
                return
            if self.imageService.isPopupAppear():
                self.clickService.tapClosePopup()
            time.sleep(0.08)
            imageService.captureScreen()
        if not self.fishing:
            return

        # Cho popup ổn định hoạt ảnh mở trước khi trích xuất màu
        time.sleep(0.15)
        imageService.captureScreen()

        if imageService.isTrash():
            print('trash')
            self.whiteCount += 1
            self.refreshCounter()
            self.clickService.tapStoreButton()
            return

        if imageService.isCard():
            self.clickService.tapOpenCard()
            return

        fishBgImg = imageService.getFishBackgroundImg()
        # Lấy pixel trung tâm vùng 9x9 tránh viền mờ
        center_pixel = fishBgImg[4][4] if len(fishBgImg) > 4 and len(fishBgImg[0]) > 4 else fishBgImg[0][0]

        if isBigFish:
            print('big fish')
            self.bigCount += 1
        elif imageService.isVvipType(fishBgImg):
            print('vvip')
            self.vvipCount += 1
        elif imageService._colorMatch(center_pixel, imageService.PURPLE_ARRAY, tol=20):
            print('purple')
            self.purpleCount += 1
        elif imageService._colorMatch(center_pixel, imageService.BLUE_ARRAY, tol=20):
            print('blue')
            self.blueCount += 1
        elif imageService._colorMatch(center_pixel, imageService.GREEN_ARRAY, tol=20):
            print('green')
            self.greenCount += 1
        else:
            # Mặc định cá trắng (cá thường), đảm bảo mọi cá câu được đều được tính vào bộ đếm
            print('white')
            self.whiteCount += 1

        self.refreshCounter()
        self.clickService.tapStoreButton()

    def solveProblem(self):
        self.imageService.captureScreen()
        if self.imageService.isPopupAppear():
            self.clickService.tapClosePopup()

    def onStop(self):
        self.fishing = False
        self.isBusy = False
        if self.threadTimer is not None:
            self.threadTimer.join()
        self.enableBut()

    def disablePopupButton(self):
        self.shutdownOptionButton.config(state=DISABLED)

    def enablePopupButton(self):
        self.shutdownOptionButton.config(state=NORMAL)

    def onOption(self):
        pass

    def refreshCounter(self):
        self.successCounter.config(text=f'Thành công  {str(self.successCount)}')
        self.failCounter.config(text=f'Thất bại  {str(self.failCount)}')
        self.whiteCounter.config(text=self.whiteCount)
        self.greenCounter.config(text=self.greenCount)
        self.blueCounter.config(text=self.blueCount)
        self.purpleCounter.config(text=self.purpleCount)
        self.vvipCounter.config(text=self.vvipCount)
        self.bigCounter.config(text=self.bigCount)

    def onDestroy(self):
        self.storeSettings()
        self.ControlWindow.destroy()
        psutil.Process(os.getpid()).terminate()


def run():
    d = UI()
    d.UI()
