use ltfishing_core::config::PRIVATE_KEY_PEM;
use ltfishing_core::coords::{action_point, scale_click, ClickAction};
use ltfishing_core::crypto::{
    decrypt_response_json, encrypt_request, encrypt_request_with_key, is_new_version_released,
};
use ltfishing_core::emu::EmuType;
use ltfishing_core::vision::{BgrColor, BgrFrame};
use rsa::pkcs8::{DecodePrivateKey, EncodePublicKey};
use rsa::RsaPrivateKey;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct CryptoFixtures {
    version_cases: Vec<VersionCase>,
    envelopes: Vec<EnvelopeCase>,
}

#[derive(Deserialize)]
struct VersionCase {
    current: String,
    latest: String,
    expected: bool,
}

#[derive(Deserialize)]
struct EnvelopeCase {
    envelope: Value,
    expected: Value,
}

#[test]
fn test_version_comparison_against_python_vectors() {
    let raw = include_str!("../../../fixtures/crypto_vectors.json");
    let fixtures: CryptoFixtures = serde_json::from_str(raw).expect("parse crypto_vectors.json");

    for case in fixtures.version_cases {
        assert_eq!(
            is_new_version_released(&case.current, &case.latest),
            case.expected,
            "version mismatch for {} vs {}",
            case.current,
            case.latest
        );
    }
    assert!(!is_new_version_released("3.1.0", "invalid.version"));
}

#[test]
fn test_decrypt_python_envelopes() {
    let raw = include_str!("../../../fixtures/crypto_vectors.json");
    let fixtures: CryptoFixtures = serde_json::from_str(raw).expect("parse crypto_vectors.json");

    for (idx, case) in fixtures.envelopes.iter().enumerate() {
        let env_str = serde_json::to_string(&case.envelope).expect("serialize envelope");
        let decrypted =
            decrypt_response_json(&env_str).unwrap_or_else(|e| panic!("case {idx} failed: {e}"));
        assert_eq!(decrypted, case.expected, "envelope {idx} mismatch");
    }
}

#[test]
fn test_rust_encrypt_decrypt_roundtrip() {
    let priv_key = RsaPrivateKey::from_pkcs8_pem(PRIVATE_KEY_PEM).expect("parse private key");
    let pub_pem = priv_key
        .to_public_key()
        .to_public_key_pem(rsa::pkcs8::LineEnding::LF)
        .expect("encode pub pem");

    let payload = r#"{"data":{"tagName":"3.2.0","name":"Tiếng Việt 🎣"}}"#;
    let env = encrypt_request_with_key(payload, &pub_pem).expect("encrypt_request_with_key");
    let env_str = serde_json::to_string(&env).expect("serialize");
    let decrypted = decrypt_response_json(&env_str).expect("decrypt");
    let expected: Value = serde_json::from_str(payload).expect("parse payload");
    assert_eq!(decrypted, expected);

    // Also verify encrypt_request using app PUBLIC_KEY_PEM produces well-formed envelope
    let req_env = encrypt_request(payload).expect("encrypt_request");
    assert!(req_env.get("data").and_then(Value::as_str).is_some());
    assert!(req_env.get("privateKey").and_then(Value::as_str).is_some());
    assert!(req_env.get("iv").and_then(Value::as_str).is_some());
}

#[derive(Deserialize)]
struct VisionFixtures {
    crop_cases: Vec<CropCase>,
    predicate_cases: Vec<PredicateCase>,
}

#[derive(Deserialize)]
struct CropCase {
    frame_w: u32,
    frame_h: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    out_w: u32,
    out_h: u32,
    top_left_bgr: [u8; 3],
    bottom_right_bgr: [u8; 3],
}

#[derive(Deserialize)]
struct Patch {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    bgr: [u8; 3],
}

#[derive(Deserialize)]
struct PredicateExpected {
    is_popup_fish: bool,
    is_white_type: bool,
    is_green_type: bool,
    is_blue_type: bool,
    is_purple_type: bool,
    is_vvip_type: bool,
    is_crowned: bool,
    is_in_closeable_result: bool,
    is_popup_appear: bool,
    is_trash: bool,
    is_card: bool,
    is_opening_card: bool,
    is_balo_appear: bool,
}

#[derive(Deserialize)]
struct PredicateCase {
    name: String,
    frame_w: u32,
    frame_h: u32,
    patches: Vec<Patch>,
    expected: PredicateExpected,
}

fn make_coord_frame(w: u32, h: u32) -> BgrFrame {
    let mut data = vec![0u8; (w * h * 3) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 3) as usize;
            data[idx] = (((x >> 8) << 4) | (y >> 8)) as u8;
            data[idx + 1] = (y & 0xFF) as u8;
            data[idx + 2] = (x & 0xFF) as u8;
        }
    }
    BgrFrame::from_bgr(w, h, data).expect("coord frame")
}

fn make_patched_frame(w: u32, h: u32, patches: &[Patch]) -> BgrFrame {
    let mut data = vec![0u8; (w * h * 3) as usize];
    for p in patches {
        for py in p.y..(p.y + p.h) {
            for px in p.x..(p.x + p.w) {
                let idx = (py * w as usize + px) * 3;
                data[idx..idx + 3].copy_from_slice(&p.bgr);
            }
        }
    }
    BgrFrame::from_bgr(w, h, data).expect("patched frame")
}

#[test]
fn test_vision_against_python_vectors() {
    let raw = include_str!("../../../fixtures/vision_vectors.json");
    let fixtures: VisionFixtures = serde_json::from_str(raw).expect("parse vision_vectors.json");

    for c in fixtures.crop_cases {
        let frame = make_coord_frame(c.frame_w, c.frame_h);
        let sub = frame.crop(c.x, c.y, c.w, c.h).expect("crop");
        assert_eq!(sub.width, c.out_w);
        assert_eq!(sub.height, c.out_h);
        assert_eq!(sub.pixel(0, 0), Some(BgrColor(c.top_left_bgr)));
        assert_eq!(
            sub.pixel(sub.width - 1, sub.height - 1),
            Some(BgrColor(c.bottom_right_bgr))
        );
    }

    for pc in fixtures.predicate_cases {
        let frame = make_patched_frame(pc.frame_w, pc.frame_h, &pc.patches);
        let crown = frame.get_fish_crown_img().expect("crown");
        let bg = frame.get_fish_background_img().expect("bg");
        let res = frame.get_result_screen_img().expect("res");
        let e = &pc.expected;
        assert_eq!(
            frame.is_popup_fish(),
            e.is_popup_fish,
            "{} is_popup_fish",
            pc.name
        );
        assert_eq!(
            bg.is_white_type(),
            e.is_white_type,
            "{} is_white_type",
            pc.name
        );
        assert_eq!(
            bg.is_green_type(),
            e.is_green_type,
            "{} is_green_type",
            pc.name
        );
        assert_eq!(
            bg.is_blue_type(),
            e.is_blue_type,
            "{} is_blue_type",
            pc.name
        );
        assert_eq!(
            bg.is_purple_type(),
            e.is_purple_type,
            "{} is_purple_type",
            pc.name
        );
        assert_eq!(
            bg.is_vvip_type(),
            e.is_vvip_type,
            "{} is_vvip_type",
            pc.name
        );
        assert_eq!(crown.is_crowned(), e.is_crowned, "{} is_crowned", pc.name);
        assert_eq!(
            res.is_in_closeable_screen(),
            e.is_in_closeable_result,
            "{} is_in_closeable_result",
            pc.name
        );
        assert_eq!(
            frame.is_popup_appear(),
            e.is_popup_appear,
            "{} is_popup_appear",
            pc.name
        );
        assert_eq!(frame.is_trash(), e.is_trash, "{} is_trash", pc.name);
        assert_eq!(frame.is_card(), e.is_card, "{} is_card", pc.name);
        assert_eq!(
            frame.is_opening_card(),
            e.is_opening_card,
            "{} is_opening_card",
            pc.name
        );
        assert_eq!(
            frame.is_balo_appear(),
            e.is_balo_appear,
            "{} is_balo_appear",
            pc.name
        );
    }
}

#[derive(Deserialize)]
struct ClickFixtures {
    cases: Vec<ClickCase>,
}

#[derive(Deserialize)]
struct SlotCase {
    slot: u8,
    out: [i32; 2],
}

#[derive(Deserialize)]
struct ClickCase {
    emu_type: String,
    win_w: u32,
    win_h: u32,
    actions: std::collections::HashMap<String, [i32; 2]>,
    inventory_slots: Vec<SlotCase>,
}

#[test]
fn test_click_scaling_against_python_vectors() {
    let raw = include_str!("../../../fixtures/click_vectors.json");
    let fixtures: ClickFixtures = serde_json::from_str(raw).expect("parse click_vectors.json");

    let map_action = |name: &str| match name {
        "Fishing" => ClickAction::Fishing,
        "Jump" => ClickAction::Jump,
        "Store" => ClickAction::Store,
        "Repair" => ClickAction::Repair,
        "OkOpenCard" => ClickAction::OkOpenCard,
        "OpenCard" => ClickAction::OpenCard,
        "OpenAllCard" => ClickAction::OpenAllCard,
        "OpenBalo" => ClickAction::OpenBalo,
        "CloseBalo" => ClickAction::CloseBalo,
        "ClosePopup" => ClickAction::ClosePopup,
        other => panic!("unknown action {other}"),
    };

    for c in fixtures.cases {
        let emu = match c.emu_type.as_str() {
            "LD" => EmuType::Ld,
            "MEMU" => EmuType::Memu,
            other => panic!("unknown emu {other}"),
        };
        for (name, exp) in &c.actions {
            let pt = action_point(map_action(name)).expect("action point");
            let (gx, gy) = scale_click(emu, c.win_w, c.win_h, pt);
            assert_eq!(
                [gx, gy],
                *exp,
                "{} {}x{} {}",
                c.emu_type,
                c.win_w,
                c.win_h,
                name
            );
        }
        for s in &c.inventory_slots {
            let pt = action_point(ClickAction::InventorySlot(s.slot)).expect("slot point");
            let (gx, gy) = scale_click(emu, c.win_w, c.win_h, pt);
            assert_eq!(
                [gx, gy],
                s.out,
                "{} {}x{} slot {}",
                c.emu_type,
                c.win_w,
                c.win_h,
                s.slot
            );
        }
    }
}

#[derive(Deserialize)]
struct PatternFixtures {
    offset_balo: usize,
    cases: Vec<PatternCase>,
}

#[derive(Deserialize)]
struct PatternCase {
    name: String,
    base_addr: usize,
    data_hex: String,
    expected: Vec<usize>,
}

fn decode_hex(s: &str) -> Vec<u8> {
    assert_eq!(s.len() % 2, 0);
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex byte"))
        .collect()
}

#[test]
fn test_pattern_vectors_against_python() {
    let raw = include_str!("../../../fixtures/pattern_vectors.json");
    let fixtures: PatternFixtures = serde_json::from_str(raw).expect("parse pattern_vectors.json");
    assert_eq!(fixtures.offset_balo, ltfishing_core::pattern::OFFSET_BALO);

    for c in fixtures.cases {
        let bytes = decode_hex(&c.data_hex);
        let got = ltfishing_core::pattern::scan_bytes_for_balo(c.base_addr, &bytes);
        assert_eq!(got, c.expected, "pattern case {}", c.name);
    }
}
