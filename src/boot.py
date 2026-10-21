import requests
import applicationProperties as appProp
from tkinter import messagebox
import UI
import webbrowser
import psutil, os
from util import isNewVersionReleased, decryptResponse
from multiprocessing import freeze_support
import hashlib


def isNotSuported(versionName):
    return True if versionName == appProp.BAD_VERSION else False


def getVersion():
    x = requests.get(appProp.VERSION_URL, timeout=2)
    data = decryptResponse(x)
    return (data.get('data').get('tagName'), data.get('data').get('name'))


def start():
    freeze_support()
    try:
        try:
            version, versionName = getVersion()
        except Exception:
            UI.run()
            return

        if isNotSuported(versionName):
            messagebox.showinfo(title='Không hỗ trợ', message='Tool không còn được hỗ trợ')
            psutil.Process(os.getpid()).terminate()
        elif isNewVersionReleased(version):
            if messagebox.askyesno(
                title='Phiên bản mới',
                message='Đã có phiên bản mới.\nBạn có muốn cập nhật không?'
            ):
                webbrowser.open(appProp.LANDING_PAGE_URL)
                psutil.Process(os.getpid()).terminate()
        UI.run()
    except Exception:
        UI.run()


if __name__ == '__main__':
    start()
