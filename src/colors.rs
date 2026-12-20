use crate::ui::{Palette, Player, Scheme};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{Color, ComponentHandle, VecModel};
use std::rc::Rc;
fn rgb(v: &serde_json::Value) -> Color {
    let s = v.as_str().unwrap();
    Color::from_argb_encoded(0xff000000 | u32::from_str_radix(&s[1..], 16).unwrap())
}
pub fn install(w: &Player) {
    let values: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("palettes.json")).unwrap();
    let model = values
        .iter()
        .map(|v| {
            let stops = v["stops"].as_array().unwrap();
            Scheme {
                name: v["name"].as_str().unwrap().into(),
                base: rgb(&v["base"]),
                surface: rgb(&v["surface"]),
                accent: rgb(&v["accent"]),
                ink: rgb(&v["ink"]),
                secondary: rgb(&v["secondary"]),
                title: rgb(&v["title"]),
                edge: rgb(&v["edge"]),
                listink: rgb(&v["listink"]),
                inverse: rgb(&v["inverse"]),
                field: rgb(&v["field"]),
                fieldink: rgb(&v["fieldink"]),
                fieldedge: rgb(&v["fieldedge"]),
                wheel: rgb(&v["wheel"]),
                wheelink: rgb(&v["wheelink"]),
                rim: rgb(&v["rim"]),
                hub: rgb(&v["hub"]),
                hubink: rgb(&v["hubink"]),
                track: rgb(&v["track"]),
                bar: rgb(&v["bar"]),
                knob: rgb(&v["knob"]),
                start: rgb(&stops[0]),
                middle: rgb(&stops[stops.len() / 2]),
                end: rgb(stops.last().unwrap()),
            }
        })
        .collect::<Vec<_>>();
    w.global::<Palette>()
        .set_choices(Rc::new(VecModel::from(model)).into());
}
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: isize, attr: u32, data: *const u32, len: u32) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn LoadImageW(module: isize, name: *const u16, kind: u32, w: i32, h: i32, flags: u32) -> isize;
    fn SendMessageW(hwnd: isize, msg: u32, kind: usize, value: isize) -> isize;
    fn GetDpiForWindow(hwnd: isize) -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> isize;
}
thread_local! { static BORDER_OK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
fn window_icon(hwnd: isize, green: bool, kind: usize) -> isize {
    let resource = if green { 2usize } else { 1usize };
    unsafe {
        let size = ((if kind == 0 { 16 } else { 32 }) * GetDpiForWindow(hwnd) / 96) as i32;
        // LR_SHARED keeps the embedded icon valid across window updates.
        LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            resource as *const u16,
            1,
            size,
            size,
            0x8000,
        )
    }
}
pub fn verify_frame(w: &Player) -> bool {
    let handle = w.window().window_handle();
    let Ok(h) = handle.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(win) = h.as_raw() else {
        return false;
    };
    let hwnd = win.hwnd.get();

    unsafe {
        let icon = SendMessageW(hwnd, 0x7f, 0, 0);
        icon != 0
            && icon == window_icon(hwnd, w.get_green_icon(), 0)
            && icon != window_icon(hwnd, !w.get_green_icon(), 0)
            && BORDER_OK.get()
    }
}
pub fn caption(w: &Player) {
    let handle = w.window().window_handle();
    let Ok(h) = handle.window_handle() else {
        return;
    };
    if let RawWindowHandle::Win32(win) = h.as_raw() {
        let p = w.global::<Palette>().get_p();
        for kind in [0, 1] {
            let icon = window_icon(win.hwnd.get(), w.get_green_icon(), kind);
            if icon != 0 {
                unsafe {
                    SendMessageW(win.hwnd.get(), 0x80, kind, icon);
                }
            }
        }
        for (attr, c) in [(34, Color::from_rgb_u8(0, 0, 0)), (35, p.base), (36, p.ink)] {
            let value = u32::from_le_bytes([c.red(), c.green(), c.blue(), 0]);
            // Older Windows versions ignore unsupported caption attributes.
            let result = unsafe { DwmSetWindowAttribute(win.hwnd.get(), attr, &value, 4) };
            if attr == 34 {
                BORDER_OK.set(result == 0 && value == 0);
            }
        }
    }
}

pub fn refresh_after_layout(w: &Player) {
    // Winit also updates the native icon when applying new window properties.
    let weak = w.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(100), move || {
        if let Some(w) = weak.upgrade() { caption(&w); }
    });
}
