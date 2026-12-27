//! Shell integration. The tooltip icon is also the way back from hidden mode.
use aigotchi::{sprites::Sprites, Action, Area, SIZE};
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Diagnostics::Debug::MessageBeep, SystemInformation::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy)]
pub struct Display {
    pub work: Area,
    pub screen: Area,
    pub primary: bool,
}
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut info) != 0 {
            let convert = |r: RECT| Area {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
            };
            (*(data as *mut Vec<Display>)).push(Display {
                work: convert(info.rcWork),
                screen: convert(info.rcMonitor),
                primary: info.dwFlags & 1 != 0,
            });
        }
        1
    }
    let mut result = Vec::<Display>::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(one),
            (&mut result as *mut Vec<Display>) as LPARAM,
        );
    }
    result.sort_by_key(|d| (!d.primary, d.screen.left, d.screen.top));
    result
}
pub fn fullscreen(pet: HWND, monitor: Area) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null()
            || fg == pet
            || fg == GetShellWindow()
            || fg == GetDesktopWindow()
            || IsIconic(fg) != 0
        {
            return false;
        }
        let mut name = [0u16; 64];
        let n = GetClassNameW(fg, name.as_mut_ptr(), 64);
        if matches!(
            String::from_utf16_lossy(&name[..n as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd"
        ) {
            return false;
        }
        let mut r: RECT = zeroed();
        GetWindowRect(fg, &mut r) != 0
            && r.left <= monitor.left
            && r.top <= monitor.top
            && r.right >= monitor.right
            && r.bottom >= monitor.bottom
            && GetWindowLongW(fg, GWL_STYLE) as u32 & WS_CAPTION == 0
    }
}
pub fn activity() -> (Option<u32>, u16) {
    unsafe {
        let mut last = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        let idle =
            (GetLastInputInfo(&mut last) != 0).then(|| GetTickCount().wrapping_sub(last.dwTime));
        let mut time = zeroed();
        GetLocalTime(&mut time);
        (idle, time.wHour)
    }
}
pub fn chime() {
    unsafe {
        MessageBeep(MB_OK);
    }
}

pub const TRAY: u32 = WM_APP + 10;
pub const OPEN: u32 = WM_APP + 11;
pub const MENU: u32 = WM_APP + 12;
pub const RESTORE: u32 = WM_APP + 13;
pub struct Icon(pub HICON);
impl Icon {
    pub fn create(sprites: &Sprites) -> Self {
        unsafe {
            let mut buf = vec![0; (SIZE * SIZE * 4) as usize];
            sprites.render(Action::Idle, 0, false, &mut buf);
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = 32;
            info.bmiHeader.biHeight = -32;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut pixels = null_mut();
            let dc = GetDC(null_mut());
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            ReleaseDC(null_mut(), dc);
            if bitmap.is_null() {
                return Self(null_mut());
            }
            let thumb = std::slice::from_raw_parts_mut(pixels as *mut u8, 32 * 32 * 4);
            for (i, pixel) in thumb.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let src = ((i / 32 * 4 + 1) * SIZE as usize + i % 32 * 4 + 1) * 4;
                pixel.copy_from_slice(&buf[src..src + 4]);
            }
            let mask = CreateBitmap(32, 32, 1, 1, [0u8; 128].as_ptr().cast());
            let icon = CreateIconIndirect(&ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask,
                hbmColor: bitmap,
            });
            DeleteObject(mask);
            DeleteObject(bitmap);
            Self(icon)
        }
    }
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                DestroyIcon(self.0);
            }
        }
    }
}
pub struct Tray {
    data: NOTIFYICONDATAW,
    _icon: Icon,
    pub available: bool,
}
impl Tray {
    pub fn new(hwnd: HWND, sprites: &Sprites) -> Self {
        unsafe {
            let mut data: NOTIFYICONDATAW = zeroed();
            data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            data.uFlags = NIF_TIP | NIF_ICON | NIF_MESSAGE;
            data.uCallbackMessage = TRAY;
            for (p, c) in data
                .szTip
                .iter_mut()
                .zip("AIgotchi • Настройки".encode_utf16())
            {
                *p = c
            }
            let icon = Icon::create(sprites);
            data.hIcon = icon.0;
            let mut tray = Self {
                data,
                _icon: icon,
                available: false,
            };
            tray.add();
            tray
        }
    }
    pub fn add(&mut self) {
        self.available = unsafe { Shell_NotifyIconW(NIM_ADD, &self.data) != 0 }
    }
    pub fn update(&mut self, s: &Sprites) {
        self._icon = Icon::create(s);
        self.data.hIcon = self._icon.0;
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data) } == 0 {
            self.add()
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }
}
pub fn taskbar_created() -> u32 {
    static MSG_ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MSG_ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}
