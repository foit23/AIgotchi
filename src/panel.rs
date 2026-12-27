//! Native modal dialog, built in dialog units so Windows scales labels and controls together.
use crate::shell::{Display, Icon};
use aigotchi::{
    preferences::Preferences,
    sprites::{Sprites, PETS},
};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{CheckDlgButton, IsDlgButtonChecked},
        Input::KeyboardAndMouse::EnableWindow,
        WindowsAndMessaging::*,
    },
};

const BUTTON: u16 = 0x80;
const LABEL: u16 = 0x82;
const COMBO: u16 = 0x85;
const RESET: i32 = 3;
const ICON: i32 = 4;
const PET: i32 = 10;
const SCALE: i32 = 11;
const OPACITY: i32 = 12;
const DISPLAY: i32 = 13;
const SPEED: i32 = 14;
const ACTIVITY: i32 = 15;
const GRAVITY: i32 = 16;
const POWER: i32 = 17;
const TIMER: i32 = 18;
const ROAM: i32 = 20;
const AUTO: i32 = 21;
const NIGHT: i32 = 22;
const SOUND: i32 = 23;
const HIDE: i32 = 24;
const STARTUP: i32 = 25;

struct Template {
    words: Vec<u16>,
}
impl Template {
    fn text(&mut self, s: &str) {
        self.words.extend(s.encode_utf16().chain([0]))
    }
    fn dword(&mut self, value: u32) {
        self.words.extend([value as u16, (value >> 16) as u16])
    }
    fn control(&mut self, class: u16, id: i32, title: &str, rect: [u16; 4], flags: u32) {
        if !self.words.len().is_multiple_of(2) {
            self.words.push(0)
        }
        self.words[4] += 1;
        self.dword(WS_CHILD | WS_VISIBLE | flags);
        self.dword(0);
        self.words.extend(rect);
        self.words.extend([id as u16, 0xffff, class]);
        self.text(title);
        self.words.push(0)
    }
    fn combo(&mut self, id: i32, label: &str, x: u16, y: u16, width: u16) {
        self.control(LABEL, -1, label, [x, y, width, 10], 0);
        self.control(
            COMBO,
            id,
            "",
            [x, y + 11, width, 112],
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
        );
    }
    fn check(&mut self, id: i32, label: &str, x: u16, y: u16, width: u16) {
        self.control(
            BUTTON,
            id,
            label,
            [x, y, width, 13],
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        );
    }
    fn group(&mut self, title: &str, rect: [u16; 4]) {
        self.control(BUTTON, -1, title, rect, BS_GROUPBOX as u32)
    }
    fn build() -> Vec<u32> {
        let mut t = Self { words: Vec::new() };
        t.dword(
            WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_SETFONT | DS_CENTER | DS_MODALFRAME) as u32,
        );
        t.dword(0);
        t.words.extend([0, 0, 0, 342, 284, 0, 0]);
        t.text("AIgotchi   •   Настройки");
        t.words.push(9);
        t.text("Segoe UI");
        t.control(LABEL, ICON, "", [13, 5, 26, 23], 3);
        t.control(
            LABEL,
            -1,
            "В меню питомца есть команда «Уложить спать».",
            [42, 5, 290, 11],
            0,
        );
        t.control(
            LABEL,
            -1,
            "Разбудить его можно щелчком или поглаживанием.",
            [42, 16, 290, 11],
            0,
        );
        t.group("Персонаж и экран", [10, 30, 322, 42]);
        t.combo(PET, "Питомец", 18, 41, 75);
        t.combo(SCALE, "Размер", 99, 41, 44);
        t.combo(OPACITY, "Непрозрачность", 149, 41, 74);
        t.combo(DISPLAY, "Монитор", 229, 41, 95);
        t.group("Движение", [10, 75, 322, 56]);
        t.combo(SPEED, "Скорость", 18, 86, 72);
        t.combo(ACTIVITY, "Активность", 96, 86, 72);
        t.combo(GRAVITY, "Гравитация", 174, 86, 72);
        t.combo(POWER, "Сила броска", 252, 86, 72);
        t.check(ROAM, "Самостоятельные прогулки и прыжки", 18, 114, 300);
        t.group("Сон", [10, 134, 322, 69]);
        t.control(
            LABEL,
            -1,
            "Засыпать после бездействия",
            [18, 147, 157, 12],
            0,
        );
        t.control(
            COMBO,
            TIMER,
            "",
            [184, 144, 140, 110],
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
        );
        t.check(
            AUTO,
            "Просыпаться при движении мыши или нажатии клавиши",
            18,
            160,
            304,
        );
        t.check(
            NIGHT,
            "Снижать активность ночью с 22:00 до 08:00",
            18,
            173,
            304,
        );
        t.check(SOUND, "Звук при пробуждении", 18, 186, 304);
        t.group("Windows", [10, 206, 322, 41]);
        t.check(
            HIDE,
            "Скрывать питомца в полноэкранных приложениях",
            18,
            216,
            304,
        );
        t.check(STARTUP, "Запускать при входе в Windows", 18, 230, 304);
        for (id, name, x, width) in [
            (RESET, "Сбросить", 10, 72),
            (IDOK, "Сохранить", 182, 74),
            (IDCANCEL, "Отмена", 262, 70),
        ] {
            t.control(
                BUTTON,
                id,
                name,
                [x, 255, width, 20],
                WS_TABSTOP
                    | if id == IDOK {
                        BS_DEFPUSHBUTTON as u32
                    } else {
                        0
                    },
            )
        }
        // Both DLGTEMPLATE and each DLGITEMTEMPLATE must start at a DWORD boundary.
        t.words.push(0);
        t.words
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| p[0] as u32 | ((p[1] as u32) << 16))
            .collect()
    }
}

struct State {
    prefs: Preferences,
    displays: Vec<String>,
    startup: Option<bool>,
    icons: Vec<Icon>,
    #[cfg(test)]
    test: bool,
}
impl State {
    unsafe fn assign(&self, hwnd: HWND, p: Preferences) {
        for (id, v) in [
            (PET, p.pet),
            (SCALE, p.scale),
            (SPEED, p.speed),
            (ACTIVITY, p.activity),
            (GRAVITY, p.gravity),
            (POWER, p.power),
            (OPACITY, p.opacity),
            (TIMER, p.sleep),
            (
                DISPLAY,
                p.monitor.min(self.displays.len().saturating_sub(1)),
            ),
        ] {
            SendDlgItemMessageW(hwnd, id, CB_SETCURSEL, v, 0);
        }
        for (id, v) in [
            (ROAM, p.roam),
            (AUTO, p.wake_on_input),
            (NIGHT, p.quiet_night),
            (SOUND, p.sound),
            (HIDE, p.hide_fullscreen),
            (STARTUP, self.startup.unwrap_or(false)),
        ] {
            CheckDlgButton(hwnd, id, u32::from(v));
        }
        self.preview(hwnd);
    }
    unsafe fn preview(&self, h: HWND) {
        let index = SendDlgItemMessageW(h, PET, CB_GETCURSEL, 0, 0) as usize;
        if let Some(icon) = self.icons.get(index) {
            SendDlgItemMessageW(h, ICON, STM_SETICON, icon.0 as usize, 0);
        }
    }
    unsafe fn init(&self, h: HWND) {
        let fill = |id, items: &[&str]| {
            for name in items {
                let text: Vec<_> = name.encode_utf16().chain([0]).collect();
                SendDlgItemMessageW(h, id, CB_ADDSTRING, 0, text.as_ptr() as isize);
            }
        };
        fill(PET, &PETS.iter().map(|p| p.name).collect::<Vec<_>>());
        fill(SCALE, &["1×", "2×", "3×", "4×"]);
        fill(OPACITY, &["100 %", "85 %", "70 %", "50 %", "30 %"]);
        fill(
            DISPLAY,
            &self.displays.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        fill(SPEED, &["Медленно", "Обычно", "Быстро"]);
        fill(ACTIVITY, &["Низкая", "Средняя", "Высокая"]);
        fill(GRAVITY, &["Слабая", "Обычная", "Сильная"]);
        fill(POWER, &["Слабая", "Обычная", "Сильная"]);
        fill(
            TIMER,
            &[
                "Никогда",
                "1 минута",
                "3 минуты",
                "5 минут",
                "10 минут",
                "15 минут",
                "30 минут",
            ],
        );
        self.assign(h, self.prefs);
        EnableWindow(GetDlgItem(h, STARTUP), self.startup.is_some() as i32);
    }
}

unsafe fn read(h: HWND) -> Preferences {
    let get = |id| SendDlgItemMessageW(h, id, CB_GETCURSEL, 0, 0).max(0) as usize;
    let on = |id| IsDlgButtonChecked(h, id) != 0;
    Preferences {
        pet: get(PET),
        scale: get(SCALE),
        speed: get(SPEED),
        activity: get(ACTIVITY),
        gravity: get(GRAVITY),
        power: get(POWER),
        opacity: get(OPACITY),
        sleep: get(TIMER),
        monitor: get(DISPLAY),
        roam: on(ROAM),
        wake_on_input: on(AUTO),
        quiet_night: on(NIGHT),
        sound: on(SOUND),
        hide_fullscreen: on(HIDE),
    }
}
unsafe extern "system" fn events(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, lp);
        let state = &*(lp as *const State);
        state.init(h);
        #[cfg(test)]
        if state.test {
            PostMessageW(h, WM_COMMAND, IDOK as usize, 0);
        }
        return 1;
    }
    let state = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut State;
    if state.is_null() {
        return 0;
    }
    match msg {
        WM_CLOSE => {
            EndDialog(h, 0);
            1
        }
        WM_COMMAND => {
            match (wp & 0xffff) as i32 {
                IDCANCEL => {
                    EndDialog(h, 0);
                }
                IDOK => {
                    let prefs = read(h);
                    let start = IsDlgButtonChecked(h, STARTUP) != 0;
                    (*state).prefs = prefs;
                    if (*state).startup.is_some() {
                        (*state).startup = Some(start)
                    }
                    EndDialog(h, 1);
                }
                RESET => (*state).assign(h, Preferences::default()),
                PET if (wp >> 16) as u32 == CBN_SELCHANGE => (*state).preview(h),
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}

fn display_names(screens: &[Display]) -> Vec<String> {
    screens
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let a = d.screen;
            format!("{} · {}×{}", i + 1, a.right - a.left, a.bottom - a.top)
        })
        .collect()
}
pub fn show(
    owner: HWND,
    prefs: Preferences,
    screens: &[Display],
    startup: Option<bool>,
) -> Result<Option<(Preferences, Option<bool>)>, String> {
    let template = Template::build();
    let icons = PETS
        .iter()
        .map(|p| Sprites::load(p).map(|s| Icon::create(&s)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut state = State {
        prefs,
        displays: display_names(screens),
        startup,
        icons,
        #[cfg(test)]
        test: true,
    };
    // Modal call owns the current thread until EndDialog; state and template outlive the window.
    let code = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null_mut()),
            template.as_ptr().cast(),
            owner,
            Some(events),
            (&mut state as *mut State) as LPARAM,
        )
    };
    match code {
        -1 => Err(std::io::Error::last_os_error().to_string()),
        1 => Ok(Some((state.prefs, state.startup))),
        _ => Ok(None),
    }
}
#[cfg(test)]
#[test]
fn round_trip_native_controls() {
    let p = Preferences {
        pet: 4,
        scale: 3,
        sleep: 6,
        activity: 0,
        gravity: 2,
        sound: true,
        ..Default::default()
    };
    let screens = crate::shell::displays();
    assert_eq!(
        show(null_mut(), p, &screens, Some(true)).unwrap(),
        Some((p, Some(true)))
    );
}
