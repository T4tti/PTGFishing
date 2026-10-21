class EmuProcess:
    def __init__(self, att, time, emuType=None, headlessPid=None, hwnd=None, renderHwnd=None):
        self.att = att
        self.time = time
        self.emuType = emuType
        self.headlessPid = headlessPid
        self.hwnd = hwnd
        self.renderHwnd = renderHwnd


class EmuDatabase:
    emuNameList: list[EmuProcess] = []
    emuList: list[EmuProcess] = []
    headlessList: list[EmuProcess] = []

    @staticmethod
    def clearMEmuList():
        EmuDatabase.emuNameList.clear()
        EmuDatabase.emuList.clear()
        EmuDatabase.headlessList.clear()

    @staticmethod
    def sortByTime():
        EmuDatabase.emuNameList.sort(key=lambda x: x.time, reverse=False)
        EmuDatabase.emuList.sort(key=lambda x: x.time, reverse=False)
        EmuDatabase.headlessList.sort(key=lambda x: x.time, reverse=False)
