//! User choices use the same order as the settings dialog.
use crate::sprites::PETS;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Preferences {
    pub pet: usize,
    pub scale: usize,
    pub speed: usize,
    pub activity: usize,
    pub gravity: usize,
    pub power: usize,
    pub opacity: usize,
    pub sleep: usize,
    pub monitor: usize,
    pub roam: bool,
    pub wake_on_input: bool,
    pub quiet_night: bool,
    pub hide_fullscreen: bool,
    pub sound: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            pet: 0,
            scale: 1,
            speed: 1,
            activity: 1,
            gravity: 1,
            power: 1,
            opacity: 0,
            sleep: 3,
            monitor: 0,
            roam: true,
            wake_on_input: true,
            quiet_night: true,
            hide_fullscreen: true,
            sound: false,
        }
    }
}
impl Preferences {
    pub fn factor(self) -> i32 {
        (self.scale.min(3) + 1) as i32
    }
    pub fn alpha(self) -> u8 {
        [255, 217, 179, 128, 77][self.opacity.min(4)]
    }
    pub fn idle_minutes(self) -> u32 {
        [0, 1, 3, 5, 10, 15, 30][self.sleep.min(6)]
    }
    pub fn serialize(self) -> String {
        [
            self.scale,
            self.speed,
            self.activity,
            self.gravity,
            self.power,
            self.opacity,
            self.sleep,
            self.monitor,
            self.wake_on_input as usize,
            self.quiet_night as usize,
            self.hide_fullscreen as usize,
            self.sound as usize,
        ]
        .map(|v| v.to_string())
        .join(",")
    }
    pub fn load(name: &str, roam: bool, values: &str) -> Self {
        let mut p = Self {
            pet: PETS.iter().position(|v| v.name == name).unwrap_or(0),
            roam,
            ..Self::default()
        };
        let mut parts = values.split(',');
        let mut get = |max, default| {
            parts
                .next()
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|&v| v <= max)
                .unwrap_or(default)
        };
        p.scale = get(3, p.scale);
        p.speed = get(2, p.speed);
        p.activity = get(2, p.activity);
        p.gravity = get(2, p.gravity);
        p.power = get(2, p.power);
        p.opacity = get(4, p.opacity);
        p.sleep = get(6, p.sleep);
        p.monitor = get(63, 0);
        p.wake_on_input = get(1, 1) > 0;
        p.quiet_night = get(1, 1) > 0;
        p.hide_fullscreen = get(1, 1) > 0;
        p.sound = get(1, 0) > 0;
        p
    }
}
