use crate::{panel, settings, shell};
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
    side: i32,
    pixels: Vec<u8>,
    alpha: u8,
}
impl Canvas {
    fn create(side: i32) -> Result<Self, String> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(last_error());
            }
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = side;
            info.bmiHeader.biHeight = -side;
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
                side,
                pixels: vec![0; (SIDE * SIDE * 4) as usize],
                alpha: 255,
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
            // Keep the sprite and eye overlays on their native grid, then replicate whole pixels.
            let side = self.side;
            sprites.render(pet.action, pet.frame(), pet.right, &mut self.pixels);
            sprites.expression(pet.action, expression, &mut self.pixels);
            GdiFlush();
            let buffer = std::slice::from_raw_parts_mut(self.bits, (side * side * 4) as usize);
            if side == SIDE {
                buffer.copy_from_slice(&self.pixels)
            } else {
                let scale = side as usize / 64;
                for (y, line) in buffer.chunks_exact_mut(side as usize * 4).enumerate() {
                    let row = (y / scale) * 2 * SIDE as usize;
                    for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let start = (row + x / scale * 2) * 4;
                        pixel.copy_from_slice(&self.pixels[start..start + 4]);
                    }
                }
            }
            let (x, y) = pet.pos();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: self.alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &POINT { x, y },
                &SIZE { cx: side, cy: side },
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
    if msg == shell::TRAY {
        match lp as u32 {
            WM_LBUTTONUP => {
                PostMessageW(hwnd, shell::OPEN, 0, 0);
            }
            WM_RBUTTONUP => {
                PostMessageW(hwnd, shell::MENU, 0, 0);
            }
            _ => {}
        }
        return 0;
    }
    if msg != 0 && msg == shell::taskbar_created() {
        PostMessageW(hwnd, shell::RESTORE, 0, 0);
        return 0;
    }
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
unsafe fn popup(
    hwnd: HWND,
    selected: usize,
    roam: bool,
    action: Action,
    hidden: bool,
    tray: bool,
) -> i32 {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    AppendMenuW(menu, MF_STRING, 16, w!("Настройки…"));
    AppendMenuW(
        menu,
        if matches!(action, Action::Fall | Action::Wake) {
            MF_GRAYED
        } else {
            MF_STRING
        },
        17,
        if action == Action::Sleep {
            w!("Разбудить")
        } else {
            w!("Уложить спать")
        },
    );
    if tray {
        AppendMenuW(
            menu,
            MF_STRING,
            18,
            if hidden {
                w!("Показать питомца")
            } else {
                w!("Скрыть питомца")
            },
        );
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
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
    PostMessageW(hwnd, WM_NULL, 0, 0);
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
        let mut prefs = settings::load();
        let mut sprites = Sprites::load(&PETS[prefs.pet])?;
        let mut tray = shell::Tray::new(hwnd, &sprites);
        let mut screens = shell::displays();
        let mut work = screens
            .get(prefs.monitor)
            .map(|d| d.work)
            .unwrap_or(work_area()?);
        let mut pet = Pet::new(work);
        pet.configure(prefs, work);
        let mut canvas = Canvas::create(pet.side())?;
        canvas.alpha = prefs.alpha();
        let mut hidden = false;
        let mut fullscreen = false;
        let mut visible = true;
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
                prefs,
                pet.right,
                expression,
            );
            match msg.message {
                shell::RESTORE => {
                    tray.add();
                    if !tray.available {
                        hidden = false
                    }
                }
                WM_LBUTTONDOWN if pet.action == Action::Sleep => {
                    pet.wake();
                }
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
                        attention.stroke(now, &pet, point);
                        if attention.stroked(now) {
                            pet.wake()
                        }
                    }
                }
                WM_LBUTTONUP if pet.action == Action::Drag => {
                    let point = cursor();
                    pet.drag(point, work);
                    let velocity = motion.finish(Instant::now(), point);
                    ReleaseCapture();
                    pet.toss(velocity)
                }
                WM_RBUTTONUP | shell::OPEN | shell::MENU if pet.action != Action::Drag => {
                    let command = if msg.message == shell::OPEN {
                        16
                    } else {
                        popup(
                            hwnd,
                            prefs.pet,
                            pet.roaming(),
                            pet.action,
                            hidden,
                            tray.available,
                        )
                    };
                    let previous = prefs;
                    match command {
                        1..=6 => prefs.pet = command as usize - 1,
                        10 => pet.special(work),
                        11 => pet.ground(work),
                        12 => {
                            DestroyWindow(hwnd);
                            break;
                        }
                        13 => {
                            scene.refresh();
                            pet.jump(work, &scene.windows)
                        }
                        14 => prefs.roam = !prefs.roam,
                        15 => {
                            if let Err(e) = settings::toggle_startup() {
                                error(&format!("Не удалось изменить автозапуск. {e}"))
                            }
                        }
                        16 => {
                            screens = shell::displays();
                            let startup = settings::startup().ok();
                            match panel::show(hwnd, prefs, &screens, startup) {
                                Ok(Some((next, start))) => {
                                    if start != startup {
                                        if let Err(e) = settings::toggle_startup() {
                                            error(&format!("Не удалось изменить автозапуск. {e}"))
                                        }
                                    }
                                    prefs = next;
                                }
                                Err(e) => error(&e),
                                _ => {}
                            }
                        }
                        17 => {
                            if pet.action == Action::Sleep {
                                pet.wake()
                            } else {
                                pet.sleep(true)
                            }
                        }
                        18 => hidden = !hidden,
                        _ => {}
                    }
                    if matches!(command, 10 | 11 | 13 | 17) {
                        hidden = false
                    }
                    if previous != prefs {
                        if previous.pet != prefs.pet {
                            sprites = Sprites::load(&PETS[prefs.pet])?;
                            tray.update(&sprites);
                        }
                        work = screens
                            .get(prefs.monitor)
                            .map(|m| m.work)
                            .unwrap_or(work_area()?);
                        pet.configure(prefs, work);
                        if pet.side() != canvas.side {
                            canvas = Canvas::create(pet.side())?
                        }
                        canvas.alpha = prefs.alpha();
                        if let Err(e) = settings::save(prefs) {
                            error(&format!("Не удалось сохранить настройки. {e}"))
                        }
                        if !prefs.hide_fullscreen {
                            fullscreen = false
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
                        screens = shell::displays();
                        if let Some(display) =
                            screens.get(prefs.monitor).or_else(|| screens.first())
                        {
                            work = display.work;
                            fullscreen =
                                prefs.hide_fullscreen && shell::fullscreen(hwnd, display.screen)
                        } else {
                            work = work_area()?;
                            fullscreen = false
                        }
                        let (idle, hour) = shell::activity();
                        pet.observe(idle, hour);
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
            if before.1 == Action::Sleep && pet.action == Action::Wake && prefs.sound {
                shell::chime()
            }
            let show = !(hidden || fullscreen);
            let restored = !visible && show;
            if visible != show {
                visible = show;
                ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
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
            if visible
                && (restored
                    || before
                        != (
                            pet.pos(),
                            pet.action,
                            pet.frame(),
                            prefs,
                            pet.right,
                            expression,
                        ))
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
            let work = work_area().unwrap();
            let mut pet = Pet::new(work);
            let mut canvas = Canvas::create(SIDE).unwrap();
            let expression = Expression {
                gaze: Some((2, 0)),
                heart: Some(3),
            };
            for character in &PETS {
                canvas
                    .draw(hwnd, &pet, &Sprites::load(character).unwrap(), expression)
                    .unwrap()
            }
            let sprite = Sprites::load(&PETS[0]).unwrap();
            pet.sleep(true);
            for scale in 0..4 {
                let prefs = aigotchi::preferences::Preferences {
                    scale,
                    opacity: scale + 1,
                    ..Default::default()
                };
                pet.configure(prefs, work);
                let mut canvas = Canvas::create(pet.side()).unwrap();
                canvas.alpha = prefs.alpha();
                canvas
                    .draw(hwnd, &pet, &sprite, Expression::default())
                    .unwrap();
                let mut bounds = zeroed();
                assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
                assert_eq!((bounds.left, bounds.top), pet.pos());
                assert_eq!(bounds.right - bounds.left, pet.side());
                assert_eq!(bounds.bottom - bounds.top, pet.side());
            }
            DestroyWindow(hwnd);
        }
    }
}
