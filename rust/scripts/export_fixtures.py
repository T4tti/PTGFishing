import json
import math
import os
import shutil
import sys
from pathlib import Path
from types import SimpleNamespace

REPO_ROOT = Path(__file__).resolve().parents[2]
SRC_DIR = REPO_ROOT / "src"
FIXTURES_DIR = REPO_ROOT / "rust" / "fixtures"
FROZEN_LIB_DIR = SRC_DIR / "build" / "exe.win-amd64-3.14" / "lib"

if FROZEN_LIB_DIR.is_dir():
    for extra in (
        FROZEN_LIB_DIR,
        FROZEN_LIB_DIR / "library.zip",
        FROZEN_LIB_DIR / "win32",
        FROZEN_LIB_DIR / "win32" / "lib",
    ):
        if extra.exists():
            sys.path.insert(0, str(extra))
sys.path.insert(0, str(SRC_DIR))

import numpy as np  # noqa: E402
from Crypto.Cipher import PKCS1_OAEP  # noqa: E402
from Crypto.Hash import SHA256  # noqa: E402
import applicationProperties as appProp  # noqa: E402
from ClickService import ClickService  # noqa: E402
from ImageServiceWin import ImageServiceWin  # noqa: E402
import ProcessService  # noqa: E402
from TranscryptService import TranscryptService  # noqa: E402
import util  # noqa: E402


def _make_server_response_envelope(plaintext: str) -> dict:
    """Encrypt a simulated server response using the public key paired with appProp.PRIVATE_KEY."""
    priv_key, iv = TranscryptService.generateAES()
    encrypted_data = TranscryptService.AESEncrypt(priv_key, iv, plaintext)
    client_pub = TranscryptService.PRIVATE_KEY.publickey()
    cipher = PKCS1_OAEP.new(client_pub, hashAlgo=SHA256)
    import base64

    encrypted_key = base64.b64encode(cipher.encrypt(base64.b64encode(priv_key))).decode("utf-8")
    encrypted_iv = base64.b64encode(cipher.encrypt(base64.b64encode(iv))).decode("utf-8")
    return {
        "data": encrypted_data,
        "privateKey": encrypted_key,
        "iv": encrypted_iv,
    }


def export_crypto_vectors() -> None:
    version_inputs = [
        ("3.1.0", "3.1.0"),
        ("3.1.0", "3.2.0"),
        ("3.1.0", "3.1.1"),
        ("3.1.0", "2.9.9"),
        ("3.1.0", "3.10.0"),
        ("3.1.0", "3.0.99"),
    ]
    orig_version = appProp.VERSION
    version_cases = []
    try:
        for current, latest in version_inputs:
            appProp.VERSION = current
            expected = util.isNewVersionReleased(latest)
            version_cases.append(
                {"current": current, "latest": latest, "expected": expected}
            )
    finally:
        appProp.VERSION = orig_version

    sample_objects = [
        {"data": {"tagName": "3.2.0", "name": "RELEASE"}},
        {"data": {"tagName": "3.1.0", "name": "DEPRECATED"}},
        {"data": {"tagName": "3.1.5", "name": "Đã có phiên bản mới — Câu cá VIP 🎣"}},
    ]

    envelopes = []
    for obj in sample_objects:
        raw_json = json.dumps(obj, ensure_ascii=False)
        env = _make_server_response_envelope(raw_json)
        # Roundtrip check in Python using real util.decryptResponse
        fake_resp = SimpleNamespace(json=lambda e=env: e)
        decrypted = util.decryptResponse(fake_resp)
        assert decrypted == obj, f"Python roundtrip failed for {obj}"
        envelopes.append({"envelope": env, "expected": obj})

    (FIXTURES_DIR / "crypto_vectors.json").write_text(
        json.dumps(
            {"version_cases": version_cases, "envelopes": envelopes},
            ensure_ascii=False,
            indent=2,
        ),
        encoding="utf-8",
    )


def _make_coord_frame(w: int, h: int) -> np.ndarray:
    xs = np.arange(w, dtype=np.uint16)[None, :]
    ys = np.arange(h, dtype=np.uint16)[:, None]
    frame = np.zeros((h, w, 3), dtype=np.uint8)
    frame[:, :, 0] = (((xs >> 8) << 4) | (ys >> 8)).astype(np.uint8)
    frame[:, :, 1] = (ys & 0xFF).astype(np.uint8)
    frame[:, :, 2] = (xs & 0xFF).astype(np.uint8)
    return frame


def _new_image_service(img: np.ndarray) -> ImageServiceWin:
    svc = object.__new__(ImageServiceWin)
    svc.IMG_PATH = None
    svc.currentImg = img
    return svc


def _apply_patches(w: int, h: int, patches: list[dict]) -> np.ndarray:
    img = np.zeros((h, w, 3), dtype=np.uint8)
    for p in patches:
        x0, y0 = p["x"], p["y"]
        pw, ph = p["w"], p["h"]
        img[y0 : y0 + ph, x0 : x0 + pw] = np.array(p["bgr"], dtype=np.uint8)
    return img


def export_vision_vectors() -> None:
    crop_rects = [
        (1200, 170, 9, 9),
        (1024, 262, 9, 9),
        (1064, 434, 1, 1),
        (1213, 390, 9, 9),
        (950, 560, 9, 9),
        (1105, 560, 9, 9),
        (217, 659, 1, 1),
    ]
    crop_cases = []
    for fw, fh in [(1280, 720), (960, 540), (1281, 721), (640, 360)]:
        svc = _new_image_service(_make_coord_frame(fw, fh))
        for x, y, w, h in crop_rects:
            sub = svc.cropImg(x, y, w, h)
            crop_cases.append(
                {
                    "frame_w": fw,
                    "frame_h": fh,
                    "x": x,
                    "y": y,
                    "w": w,
                    "h": h,
                    "out_w": int(sub.shape[1]),
                    "out_h": int(sub.shape[0]),
                    "top_left_bgr": [int(v) for v in sub[0, 0]],
                    "bottom_right_bgr": [int(v) for v in sub[-1, -1]],
                }
            )

    scenarios = [
        {
            "name": "all_false_black",
            "patches": [],
        },
        {
            "name": "popup_fish_white_and_crown",
            "patches": [
                {"x": 1200, "y": 170, "w": 9, "h": 9, "bgr": [255, 255, 255]},
                {"x": 1064, "y": 434, "w": 1, "h": 1, "bgr": [230, 240, 248]},
                {"x": 1024, "y": 262, "w": 9, "h": 9, "bgr": [197, 224, 228]},
                {"x": 1035, "y": 154, "w": 2, "h": 2, "bgr": [24, 189, 241]},
            ],
        },
        {
            "name": "green_fish_within_tolerance",
            "patches": [
                {"x": 1200, "y": 170, "w": 9, "h": 9, "bgr": [252, 251, 255]},
                {"x": 1064, "y": 434, "w": 1, "h": 1, "bgr": [230, 240, 248]},
                {"x": 1024, "y": 262, "w": 9, "h": 9, "bgr": [105, 225, 165]},
            ],
        },
        {
            "name": "blue_fish_store_tol20",
            "patches": [
                {"x": 1200, "y": 170, "w": 9, "h": 9, "bgr": [255, 255, 255]},
                {"x": 1064, "y": 434, "w": 1, "h": 1, "bgr": [230, 240, 248]},
                {"x": 1024, "y": 262, "w": 9, "h": 9, "bgr": [205, 190, 95]},
            ],
        },
        {
            "name": "purple_fish",
            "patches": [
                {"x": 1200, "y": 170, "w": 9, "h": 9, "bgr": [255, 255, 255]},
                {"x": 1064, "y": 434, "w": 1, "h": 1, "bgr": [230, 240, 248]},
                {"x": 1024, "y": 262, "w": 9, "h": 9, "bgr": [232, 147, 231]},
            ],
        },
        {
            "name": "vvip_gradient_row0",
            "patches": [
                {"x": 1200, "y": 170, "w": 9, "h": 9, "bgr": [255, 255, 255]},
                {"x": 1064, "y": 434, "w": 1, "h": 1, "bgr": [230, 240, 248]},
                {"x": 1024, "y": 262, "w": 9, "h": 9, "bgr": [180, 180, 240]},
                {"x": 1026, "y": 262, "w": 1, "h": 1, "bgr": [181, 180, 240]},
            ],
        },
        {
            "name": "card_and_result_and_balo",
            "patches": [
                {"x": 950, "y": 560, "w": 9, "h": 9, "bgr": [243, 197, 65]},
                {"x": 1105, "y": 560, "w": 9, "h": 9, "bgr": [241, 199, 63]},
                {"x": 680, "y": 603, "w": 9, "h": 9, "bgr": [243, 197, 65]},
                {"x": 580, "y": 545, "w": 1, "h": 1, "bgr": [243, 197, 65]},
                {"x": 217, "y": 659, "w": 1, "h": 1, "bgr": [243, 197, 65]},
                {"x": 1213, "y": 390, "w": 9, "h": 9, "bgr": [66, 65, 228]},
            ],
        },
    ]

    predicate_cases = []
    for sc in scenarios:
        img = _apply_patches(1280, 720, sc["patches"])
        svc = _new_image_service(img)
        crown_img = svc.getFishCrownImg()
        bg_img = svc.getFishBackgroundImg()
        res_img = svc.getResultScreenImg()
        predicate_cases.append(
            {
                "name": sc["name"],
                "frame_w": 1280,
                "frame_h": 720,
                "patches": sc["patches"],
                "expected": {
                    "is_popup_fish": bool(svc.isPopupFish()),
                    "is_white_type": bool(svc.isWhiteType(bg_img)),
                    "is_green_type": bool(svc.isGreenType(bg_img)),
                    "is_blue_type": bool(svc.isBlueType(bg_img)),
                    "is_purple_type": bool(svc.isPurpleType(bg_img)),
                    "is_vvip_type": bool(svc.isVvipType(bg_img)),
                    "is_crowned": bool(svc.isCrowned(crown_img)),
                    "is_in_closeable_result": bool(svc.isInCloseable(res_img)),
                    "is_popup_appear": bool(svc.isPopupAppear()),
                    "is_trash": bool(svc.isTrash()),
                    "is_card": bool(svc.isCard()),
                    "is_opening_card": bool(svc.isOpenningCard()),
                    "is_balo_appear": bool(svc.isBaloAppear()),
                },
            }
        )

    (FIXTURES_DIR / "vision_vectors.json").write_text(
        json.dumps(
            {"crop_cases": crop_cases, "predicate_cases": predicate_cases},
            indent=2,
        ),
        encoding="utf-8",
    )


def export_click_vectors() -> None:
    named_points = {
        "Fishing": (1020, 440),
        "Jump": (1130, 570),
        "Store": (926, 610),
        "Repair": (650, 540),
        "OkOpenCard": (634, 616),
        "OpenCard": (1030, 570),
        "OpenAllCard": (217, 659),
        "OpenBalo": (1223, 404),
        "CloseBalo": (1230, 60),
        "ClosePopup": (650, 540),
    }

    cases = []
    for emu_type in ("LD", "MEMU"):
        for win_w, win_h in [(1280, 720), (960, 540), (1600, 900), (1279, 719)]:
            cs = object.__new__(ClickService)
            cs.EMULATOR_TYPE = emu_type
            cs.winWidth = win_w
            cs.winHeight = win_h
            cs.widthRatio, cs.heightRatio = cs.getWindowWidthHeightRatio()
            off_x = cs.OFFSET_LEFT_MEMU if emu_type == "MEMU" else cs.OFFSET_LEFT_LD
            off_y = cs.OFFSET_TOP_MEMU if emu_type == "MEMU" else cs.OFFSET_TOP_LD

            actions = {}
            for name, (x, y) in named_points.items():
                actions[name] = [
                    math.ceil(x * cs.widthRatio) + off_x,
                    math.ceil(y * cs.heightRatio) + off_y,
                ]
            slots = []
            for pos in range(1, 19):
                col = (pos - 1) % 6
                row = (pos - 1) // 6
                x = cs.INVENTORY_X[col]
                y = cs.INVENTORY_Y[row]
                slots.append(
                    {
                        "slot": pos,
                        "out": [
                            math.ceil(x * cs.widthRatio) + off_x,
                            math.ceil(y * cs.heightRatio) + off_y,
                        ],
                    }
                )
            cases.append(
                {
                    "emu_type": emu_type,
                    "win_w": win_w,
                    "win_h": win_h,
                    "actions": actions,
                    "inventory_slots": slots,
                }
            )

    (FIXTURES_DIR / "click_vectors.json").write_text(
        json.dumps({"cases": cases}, indent=2),
        encoding="utf-8",
    )


def _python_scan_buffer(base_addr: int, chunk_bytes: bytes) -> list[int]:
    matches = []
    n = len(chunk_bytes)
    if n < ProcessService._PATTERN_LENGTH:
        return matches
    pos = 0
    limit = n - ProcessService._PATTERN_LENGTH
    while pos <= limit:
        idx = chunk_bytes.find(ProcessService._PATTERN_PREFIX, pos)
        if idx == -1 or idx > limit:
            break
        if chunk_bytes[idx + 12 : idx + 14] == ProcessService._PATTERN_SUFFIX:
            matches.append(base_addr + idx + ProcessService.offsetBalo)
        pos = idx + 1
    return matches


def export_pattern_vectors() -> None:
    pref = ProcessService._PATTERN_PREFIX
    suff = ProcessService._PATTERN_SUFFIX
    cases = []

    # 1. Exact match at 0 + wildcard bytes
    buf1 = pref + b"\x11\x22\x33\x44\x55\x66" + suff + b"\xaa\xbb"
    cases.append(
        {
            "name": "match_at_zero",
            "base_addr": 0x1000,
            "data_hex": buf1.hex(),
            "expected": _python_scan_buffer(0x1000, buf1),
        }
    )

    # 2. Near-miss wrong suffix + valid match later
    buf2 = pref + b"\x00\x00\x00\x00\x00\x00\x00\x01" + b"\xff" * 4 + pref + b"\xde\xad\xbe\xef\x01\x02" + suff
    cases.append(
        {
            "name": "near_miss_then_match",
            "base_addr": 0x20000,
            "data_hex": buf2.hex(),
            "expected": _python_scan_buffer(0x20000, buf2),
        }
    )

    # 3. Overlapping prefix inside 14-byte window
    buf3 = pref + pref[:6] + b"\x00\x00" + b"\x99" * 6 + suff
    cases.append(
        {
            "name": "overlapping_prefix",
            "base_addr": 0x5000,
            "data_hex": buf3.hex(),
            "expected": _python_scan_buffer(0x5000, buf3),
        }
    )

    # 4. Short buffer < 14 bytes
    buf4 = pref + b"\x00\x00"
    cases.append(
        {
            "name": "too_short",
            "base_addr": 0x0,
            "data_hex": buf4.hex(),
            "expected": _python_scan_buffer(0x0, buf4),
        }
    )

    (FIXTURES_DIR / "pattern_vectors.json").write_text(
        json.dumps(
            {"offset_balo": ProcessService.offsetBalo, "cases": cases},
            indent=2,
        ),
        encoding="utf-8",
    )


def export_letong_sample() -> None:
    shutil.copyfile(SRC_DIR / "LETONG", FIXTURES_DIR / "letong_sample.bin")


def main() -> None:
    FIXTURES_DIR.mkdir(parents=True, exist_ok=True)
    export_crypto_vectors()
    export_vision_vectors()
    export_click_vectors()
    export_pattern_vectors()
    export_letong_sample()
    print("Exported all golden fixtures successfully.")


if __name__ == "__main__":
    main()
