from cx_Freeze import setup, Executable

build_exe_options = {
    'packages': [
        'tkinter',
        'cv2',
        'numpy',
        'PIL',
        'pymem',
        'psutil',
        'win32gui',
        'win32ui',
        'win32api',
        'win32con',
        'Crypto',
        'requests',
    ],
    'include_files': [
        ('assets', 'assets'),
        ('LETONG', 'LETONG'),
    ],
}

setup(
    name='LTFishing',
    version='1.2',
    description='LT Fishing Auto Tool',
    options={'build_exe': build_exe_options},
    executables=[
        Executable(
            'boot.py',
            base='gui',
            target_name='LTFishing.exe',
            icon='assets/icons8-shark-lineal-color-96.ico',
        )
    ],
)
