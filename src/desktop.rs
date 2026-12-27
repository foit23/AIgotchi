use crate::settings;
use aigotchi::{
    interaction::{Attention, Expression, Throw},
    sprites::{Sprites, PETS},
    Action, Area, Pet, Surface, SIZE as SIDE,
};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn last_error() -> String {
    std::io::Error::last_os_error().to_string()
}
pub fn error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            w!("AIgotchi"),
            MB_ICONERROR,
        );
    }
}

struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u8,
}
impl Canvas {
    fn create() -> Result<Self, String> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(last_error());
            }
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = SIDE;
            info.bmiHeader.biHeight = -SIDE;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                let e = last_error();
                DeleteDC(dc);
                return Err(e);
            }
            let original = SelectObject(dc, bitmap);
            if original.is_null() {
                let e = last_error();
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Err(e);
            }
            Ok(Self {
                dc,
                bitmap,
                original,
                bits: bits.cast(),
            })
        }
    }
    fn draw(
        &mut self,
        hwnd: HWND,
        pet: &Pet,
        sprites: &Sprites,
        expression: Expression,
    ) -> Result<(), String> {
        unsafe {
            // A top-down 32-bit DIB has exactly SIDE * 4 bytes in each scanline.
            GdiFlush();
            let buffer = std::slice::from_raw_parts_mut(self.bits, (SIDE * SIDE * 4) as usize);
            sprites.render(pet.action, pet.frame(), pet.right, buffer);
            sprites.expression(pet.action, expression, buffer);
            let (x, y) = pet.pos();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &POINT { x, y },
                &SIZE { cx: SIDE, cy: SIDE },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(last_error());
            }
            Ok(())
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
fn area(r: RECT) -> Area {
    Area {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}
fn work_area() -> Result<Area, String> {
    unsafe {
        let mut r: RECT = zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0) == 0 {
            return Err(last_error());
        }
        Ok(area(r))
    }
}
fn cursor() -> (i32, i32) {
    unsafe {
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        (p.x, p.y)
    }
}

struct Scene {
    pet: HWND,
    windows: Vec<Surface>,
}
impl Scene {
    fn refresh(&mut self) {
        self.windows.clear();
        unsafe {
            EnumWindows(Some(collect), (self as *mut Scene) as LPARAM);
        }
    }
}
unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
    // EnumWindows calls synchronously, with a pointer to the current thread's Scene.
    let scene = &mut *(param as *mut Scene);
    if hwnd == scene.pet
        || IsWindowVisible(hwnd) == 0
        || IsIconic(hwnd) != 0
        || hwnd == GetShellWindow()
    {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    if cloaked != 0 {
        return 1;
    }
    let mut r: RECT = zeroed();
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        (&mut r as *mut RECT).cast(),
        size_of::<RECT>() as u32,
    ) < 0
        && GetWindowRect(hwnd, &mut r) == 0
    {
        return 1;
    }
    if r.right - r.left >= 64 && r.bottom - r.top >= 32 {
        scene.windows.push(Surface {
            id: hwnd as usize,
            bounds: area(r),
        })
    }
    1
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
unsafe fn popup(hwnd: HWND, selected: usize, roam: bool) -> i32 {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    for (i, p) in PETS.iter().enumerate() {
        let flags = if selected == i { MF_CHECKED } else { MF_STRING };
        AppendMenuW(menu, flags, i + 1, wide(p.name).as_ptr());
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 10, w!("Особая анимация"));
    AppendMenuW(menu, MF_STRING, 11, w!("На панель задач"));
    AppendMenuW(menu, MF_STRING, 13, w!("Прыгнуть"));
    AppendMenuW(
        menu,
        if roam { MF_CHECKED } else { MF_STRING },
        14,
        w!("Самостоятельное движение"),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let startup_flag = match settings::startup() {
        Ok(true) => MF_CHECKED,
        Ok(false) => MF_STRING,
        Err(_) => MF_GRAYED,
    };
    AppendMenuW(menu, startup_flag, 15, w!("Запускать при входе в Windows"));
    AppendMenuW(menu, MF_STRING, 12, w!("Выход"));
    let (x, y) = cursor();
    SetForegroundWindow(hwnd);
    let result = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, hwnd, null());
    DestroyMenu(menu);
    result
}

pub fn run() -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let class = w!("AIgotchiDesktopPet");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(last_error());
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class,
            w!("AIgotchi"),
            WS_POPUP,
            0,
            0,
            SIDE,
            SIDE,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(last_error());
        }
        let mut canvas = Canvas::create()?;
        let (mut selected, roam) = settings::load();
        let mut sprites = Sprites::load(&PETS[selected])?;
        let mut work = work_area()?;
        let mut pet = Pet::new(work);
        pet.set_roaming(roam);
        let mut motion = Throw::default();
        let mut attention = Attention::default();
        let mut expression = Expression::default();
        let mut scene = Scene {
            pet: hwnd,
            windows: Vec::new(),
        };
        canvas.draw(hwnd, &pet, &sprites, expression)?;
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let mut last = Instant::now();
        let mut checked = last;
        let mut interval = 100;
        if SetTimer(hwnd, 1, interval, None) == 0 {
            return Err(last_error());
        }
        let mut msg: MSG = zeroed();
        loop {
            let status = GetMessageW(&mut msg, null_mut(), 0, 0);
            if status < 0 {
                return Err(last_error());
            }
            if status == 0 {
                break;
            }
            let before = (
                pet.pos(),
                pet.action,
                pet.frame(),
                selected,
                pet.right,
                expression,
            );
            match msg.message {
                WM_LBUTTONDOWN => {
                    SetCapture(hwnd);
                    let point = cursor();
                    motion.start(Instant::now(), point);
                    attention = Attention::default();
                    pet.grab(point)
                }
                WM_MOUSEMOVE => {
                    let point = cursor();
                    let now = Instant::now();
                    if pet.action == Action::Drag {
                        motion.sample(now, point);
                        pet.drag(point, work)
                    } else {
                        attention.stroke(now, &pet, point)
                    }
                }
                WM_LBUTTONUP if pet.action == Action::Drag => {
                    let point = cursor();
                    pet.drag(point, work);
                    let velocity = motion.finish(Instant::now(), point);
                    ReleaseCapture();
                    pet.toss(velocity)
                }
                WM_RBUTTONUP if pet.action != Action::Drag => {
                    let command = popup(hwnd, selected, pet.roaming());
                    match command {
                        n @ 1..=6 => {
                            selected = n as usize - 1;
                            sprites = Sprites::load(&PETS[selected])?
                        }
                        10 => pet.special(work),
                        11 => pet.ground(work),
                        13 => {
                            scene.refresh();
                            pet.jump(work, &scene.windows)
                        }
                        14 => pet.set_roaming(!pet.roaming()),
                        15 => {
                            if let Err(e) = settings::toggle_startup() {
                                error(&format!("Не удалось изменить автозапуск. {e}"))
                            }
                        }
                        12 => {
                            DestroyWindow(hwnd);
                            break;
                        }
                        _ => {}
                    }
                    if matches!(command, 1..=6 | 14) {
                        if let Err(e) = settings::save(selected, pet.roaming()) {
                            error(&format!("Не удалось сохранить настройки. {e}"))
                        }
                    }
                    attention = Attention::default();
                    last = Instant::now()
                }
                WM_TIMER => {
                    let now = Instant::now();
                    let dt = now.duration_since(last).as_secs_f64().min(0.15);
                    last = now;
                    if checked.elapsed().as_millis() >= 500 {
                        work = work_area()?;
                        checked = now
                    }
                    if pet.action == Action::Drag && GetCapture() != hwnd {
                        pet.release()
                    }
                    if pet.needs_windows() {
                        scene.refresh()
                    } else {
                        scene.windows.clear()
                    }
                    pet.tick(dt, work, &scene.windows)
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
            }
            let delay = match pet.action {
                Action::Walk | Action::Fall => 16,
                Action::Sit => 50,
                Action::Special if pet.needs_windows() => 50,
                _ => 100,
            };
            if delay != interval {
                interval = delay;
                last = Instant::now();
                if SetTimer(hwnd, 1, interval, None) == 0 {
                    return Err(last_error());
                }
            }
            expression = attention.expression(Instant::now(), &pet, cursor());
            if before
                != (
                    pet.pos(),
                    pet.action,
                    pet.frame(),
                    selected,
                    pet.right,
                    expression,
                )
            {
                canvas.draw(hwnd, &pet, &sprites, expression)?
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_into_hidden_layered_window() {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("AIgotchi render test"),
                WS_POPUP,
                0,
                0,
                SIDE,
                SIDE,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!hwnd.is_null(), "{}", last_error());
            let mut canvas = Canvas::create().unwrap();
            let pet = Pet::new(work_area().unwrap());
            let expression = Expression {
                gaze: Some((2, 0)),
                heart: Some(3),
            };
            for character in &PETS {
                canvas
                    .draw(hwnd, &pet, &Sprites::load(character).unwrap(), expression)
                    .unwrap()
            }
            let mut bounds = zeroed();
            assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
            assert_eq!((bounds.left, bounds.top), pet.pos());
            DestroyWindow(hwnd);
        }
    }
}
