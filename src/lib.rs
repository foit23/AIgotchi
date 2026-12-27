//! Shared simulation and pixel conversion. No OS calls are required for tests.
mod flight;
pub mod preferences;
use preferences::Preferences;
pub mod interaction;
pub mod sprites;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Action {
    Idle,
    Drag,
    Fall,
    Sit,
    Walk,
    Special,
    Sleep,
    Wake,
}
use Action::*;

pub const ACTIONS: [Action; 8] = [Idle, Drag, Fall, Sit, Walk, Special, Sleep, Wake];
pub const FRAMES: [usize; 8] = [24, 12, 8, 24, 10, 30, 24, 12];
pub const SCALE: i32 = 2;
pub const SIZE: i32 = 64 * SCALE;

#[derive(Debug, Clone, Copy)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[derive(Debug, Clone, Copy)]
pub struct Surface {
    pub id: usize,
    pub bounds: Area,
}

#[derive(Clone, Copy)]
struct Perch {
    id: usize,
    offset: i32,
}

pub struct Pet {
    pub x: f64,
    pub y: f64,
    pub action: Action,
    pub right: bool,
    age: f64,
    flight: flight::Flight,
    seat: Option<Perch>,
    grab: (i32, i32),
    perched_for: f64,
    next_trick: f64,
    prefs: Preferences,
    manual_sleep: bool,
    night: bool,
    hops: u32,
    walks: u32,
}

impl Pet {
    pub fn new(area: Area) -> Self {
        let mut p = Self {
            x: (area.right - SIZE - 60) as f64,
            y: 0.,
            action: Idle,
            right: false,
            age: 0.,
            flight: Default::default(),
            seat: None,
            grab: (0, 0),
            perched_for: 0.,
            next_trick: 5.,
            prefs: Preferences::default(),
            manual_sleep: false,
            night: false,
            hops: 0,
            walks: 0,
        };
        p.ground(area);
        p
    }
    fn enter(&mut self, action: Action) {
        self.action = action;
        self.age = 0.;
        if !matches!(action, Sit | Special | Sleep | Wake) {
            self.seat = None
        }
    }
    pub fn frame(&self) -> usize {
        (self.age * 10.) as usize % FRAMES[self.action as usize]
    }
    pub fn pos(&self) -> (i32, i32) {
        (self.x.round() as i32, self.y.round() as i32)
    }
    pub fn side(&self) -> i32 {
        64 * self.prefs.factor()
    }
    fn feet(&self) -> i32 {
        60 * self.prefs.factor()
    }
    fn ledge(&self) -> i32 {
        50 * self.prefs.factor()
    }
    fn tempo(&self) -> f64 {
        let rate = [0.6, 1., 1.5][self.prefs.activity.min(2)];
        if self.prefs.quiet_night && self.night {
            rate * 0.5
        } else {
            rate
        }
    }
    fn gravity(&self) -> f64 {
        [1350., 2050., 2950.][self.prefs.gravity.min(2)]
    }
    pub fn configure(&mut self, options: Preferences, a: Area) {
        let old = self.side();
        let prev = self.prefs;
        if options.roam != prev.roam {
            self.set_roaming(options.roam)
        }
        self.prefs = options;
        if options.monitor != prev.monitor {
            let asleep = self.action == Sleep;
            self.x = (a.right - self.side() - 60) as f64;
            self.ground(a);
            if asleep {
                self.sleep(self.manual_sleep)
            }
        } else if self.side() != old {
            self.x += ((old - self.side()) / 2) as f64;
            if self.seat.is_none() && !matches!(self.action, Drag | Fall) {
                self.y = (a.bottom - self.feet()) as f64
            } else {
                let anchor = if matches!(self.action, Sleep | Wake | Special) {
                    60
                } else {
                    50
                };
                self.y += ((old - self.side()) * anchor / 64) as f64
            }
            self.constrain(a)
        }
        if prev.sleep != options.sleep && self.action == Sleep && !self.manual_sleep {
            self.wake()
        }
    }
    pub fn sleep(&mut self, manual: bool) {
        if matches!(self.action, Drag | Fall | Sleep | Wake) {
            return;
        }
        if self.seat.is_some() && self.action == Sit {
            self.y -= (self.feet() - self.ledge()) as f64;
        }
        self.manual_sleep = manual;
        self.enter(Sleep)
    }
    pub fn wake(&mut self) {
        if self.action == Sleep {
            self.enter(Wake);
            self.perched_for = 0.;
            self.next_trick = 5.;
        }
    }
    pub fn observe(&mut self, idle_ms: Option<u32>, hour: u16) {
        self.night = !(8..22).contains(&hour);
        let Some(ms) = idle_ms else { return };
        let delay = self.prefs.idle_minutes() * 60_000;
        if self.action == Sleep {
            if !self.manual_sleep && self.prefs.wake_on_input && ms < delay {
                self.wake()
            }
        } else if delay > 0 && ms >= delay && matches!(self.action, Idle | Sit | Walk) {
            self.sleep(false)
        }
    }
    pub fn roaming(&self) -> bool {
        self.prefs.roam
    }
    pub fn set_roaming(&mut self, on: bool) {
        self.prefs.roam = on;
        self.perched_for = 0.;
        self.next_trick = 5.;
        if !on && self.action == Walk {
            self.enter(Idle)
        }
    }
    pub fn needs_windows(&self) -> bool {
        self.seat.is_some()
            || self.action == Fall
            || (self.prefs.roam && self.action == Idle && self.age >= 6. / self.tempo() - 0.25)
    }
    fn constrain(&mut self, a: Area) {
        self.x = self
            .x
            .clamp(a.left as f64, (a.right - self.side()).max(a.left) as f64);
        self.y = self
            .y
            .clamp(a.top as f64, (a.bottom - self.feet()).max(a.top) as f64)
    }
    pub fn ground(&mut self, a: Area) {
        self.hops = 0;
        self.enter(Idle);
        self.y = (a.bottom - self.feet()) as f64;
        self.constrain(a)
    }
    pub fn special(&mut self, a: Area) {
        if self.seat.is_some() {
            if self.action == Sit {
                self.y -= (self.feet() - self.ledge()) as f64;
                self.constrain(a)
            }
        } else {
            self.ground(a)
        }
        self.enter(Special);
        self.next_trick = self.perched_for + 15.;
    }
    pub fn grab(&mut self, mouse: (i32, i32)) {
        self.hops = 0;
        let (x, y) = self.pos();
        self.grab = (mouse.0 - x, mouse.1 - y);
        self.enter(Drag)
    }
    pub fn drag(&mut self, mouse: (i32, i32), a: Area) {
        if self.action == Drag {
            self.x = (mouse.0 - self.grab.0) as f64;
            self.y = (mouse.1 - self.grab.1) as f64;
            self.constrain(a)
        }
    }
    pub fn release(&mut self) {
        self.toss((0., 0.))
    }
    pub fn toss(&mut self, v: (f64, f64)) {
        if self.action == Drag {
            let power = [0.5, 1., 1.45][self.prefs.power.min(2)];
            self.launch((v.0 * power, v.1 * power), flight::Goal::Any)
        }
    }
    fn follow(&mut self, a: Area, windows: &[Surface], perch: Perch) -> bool {
        let Some((i, w)) = windows.iter().enumerate().find(|(_, w)| w.id == perch.id) else {
            return false;
        };
        let center = w.bounds.left + perch.offset;
        let edge = w.bounds.top;
        if center < a.left + self.side() / 2
            || center > a.right - self.side() / 2
            || edge < a.top + self.ledge()
            || edge > a.bottom - self.feet() + self.ledge()
            || !Self::visible(windows, i, center)
        {
            return false;
        }
        self.x = (center - self.side() / 2) as f64;
        self.y = (edge
            - if self.action == Sit {
                self.ledge()
            } else {
                self.feet()
            })
        .max(a.top) as f64;
        true
    }
    pub fn tick(&mut self, dt: f64, a: Area, windows: &[Surface]) {
        self.age += dt;
        if self.action == Wake && self.age >= 1.2 {
            self.enter(if self.seat.is_some() { Sit } else { Idle })
        }
        let tempo = self.tempo();
        if let Some(perch) = self.seat {
            if self.action == Special && self.age >= 3. {
                self.enter(Sit)
            }
            if !self.follow(a, windows, perch) {
                self.launch((0., 0.), flight::Goal::Any);
                return;
            }
            if matches!(self.action, Sit | Special) {
                self.perched_for += dt * tempo
            };
            if self.prefs.roam && self.action == Sit {
                if self.perched_for >= 19. {
                    self.jump(a, windows)
                } else if self.perched_for >= self.next_trick {
                    self.special(a)
                }
            }
            return;
        }
        match self.action {
            Drag => {}
            Fall => self.fly(dt, a, windows),
            Idle | Special | Walk | Sleep | Wake => {
                self.y = (a.bottom - self.feet()) as f64;
                match self.action {
                    Idle if self.prefs.roam && self.age * tempo >= 6. => {
                        if !self.try_window(a, windows) {
                            self.walks = self.walks.wrapping_add(1);
                            if self.walks.is_multiple_of(3) {
                                self.special(a)
                            } else {
                                self.enter(Walk)
                            }
                        }
                    }
                    Special if self.age >= 3. => self.enter(Idle),
                    Walk => {
                        let speed = [55., 90., 145.][self.prefs.speed.min(2)];
                        self.x += if self.right { speed * dt } else { -speed * dt };
                        if self.x <= a.left as f64 {
                            self.right = true
                        }
                        if self.x >= (a.right - self.side()) as f64 {
                            self.right = false
                        }
                        if self.age >= 4. {
                            self.enter(Idle)
                        }
                    }
                    _ => {}
                }
            }
            Sit => self.ground(a),
        }
        self.constrain(a)
    }
}
