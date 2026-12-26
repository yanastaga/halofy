// Nomor tombol keyboard yang dipakai Halofy, sama dengan yang di Windows, dan penerjemah dari winit.
#![allow(clippy::upper_case_acronyms, non_camel_case_types)]
use winit::event::KeyEvent;
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VIRTUAL_KEY(pub u16);
macro_rules! nomor {
    ($($n:ident = $v:expr),* $(,)?) => { $(pub const $n: VIRTUAL_KEY = VIRTUAL_KEY($v);)* };
}
nomor!(
    VK_BACK = 8, VK_TAB = 9, VK_RETURN = 13, VK_ESCAPE = 27, VK_SPACE = 32, VK_PRIOR = 33, VK_NEXT = 34, VK_END = 35, VK_HOME = 36,
    VK_LEFT = 37, VK_UP = 38, VK_RIGHT = 39, VK_DOWN = 40, VK_DELETE = 46, VK_F11 = 122, VK_OEM_COMMA = 188, VK_OEM_2 = 191,
    VK_A = 65, VK_B = 66, VK_C = 67, VK_F = 70, VK_H = 72, VK_K = 75, VK_L = 76, VK_M = 77, VK_N = 78, VK_P = 80, VK_Q = 81, VK_R = 82, VK_S = 83, VK_V = 86, VK_X = 88,
);
fn bernama(k: NamedKey) -> Option<VIRTUAL_KEY> {
    Some(match k {
        NamedKey::Backspace => VK_BACK,
        NamedKey::Tab => VK_TAB,
        NamedKey::Enter => VK_RETURN,
        NamedKey::Escape => VK_ESCAPE,
        NamedKey::Space => VK_SPACE,
        NamedKey::PageUp => VK_PRIOR,
        NamedKey::PageDown => VK_NEXT,
        NamedKey::End => VK_END,
        NamedKey::Home => VK_HOME,
        NamedKey::ArrowLeft => VK_LEFT,
        NamedKey::ArrowUp => VK_UP,
        NamedKey::ArrowRight => VK_RIGHT,
        NamedKey::ArrowDown => VK_DOWN,
        NamedKey::Delete => VK_DELETE,
        NamedKey::F11 => VK_F11,
        _ => return None,
    })
}
fn huruf(s: &str) -> Option<VIRTUAL_KEY> {
    let c = s.chars().next()?.to_ascii_uppercase();
    Some(match c {
        'A'..='Z' | '0'..='9' => VIRTUAL_KEY(c as u16),
        ' ' => VK_SPACE,
        ',' => VK_OEM_COMMA,
        '/' => VK_OEM_2,
        _ => return None,
    })
}
/// Hurufnya menurut susunan keyboard user; kalau bukan huruf Latin (misalnya Arab), menurut letak tombolnya.
pub fn dari(e: &KeyEvent) -> VIRTUAL_KEY {
    match e.key_without_modifiers() {
        Key::Named(k) => bernama(k),
        Key::Character(s) => huruf(&s),
        _ => None,
    }
    .or_else(|| {
        let PhysicalKey::Code(k) = e.physical_key else { return None };
        let n = format!("{k:?}");
        match k {
            KeyCode::Comma => Some(VK_OEM_COMMA),
            KeyCode::Slash => Some(VK_OEM_2),
            _ => n.strip_prefix("Key").and_then(huruf),
        }
    })
    .unwrap_or(VIRTUAL_KEY(0))
}
/// Hanya untuk pengujian: tombol menurut namanya.
#[cfg(feature = "uji")]
pub fn menurut_nama(s: &str) -> VIRTUAL_KEY {
    match s {
        "enter" => VK_RETURN,
        "esc" => VK_ESCAPE,
        "tab" => VK_TAB,
        "hapus" => VK_BACK,
        "atas" => VK_UP,
        "bawah" => VK_DOWN,
        "kiri" => VK_LEFT,
        "kanan" => VK_RIGHT,
        "f11" => VK_F11,
        _ => VIRTUAL_KEY(s.parse().ok().filter(|n| *n > 9).or(huruf(s).map(|k| k.0)).unwrap_or(0)),
    }
}
