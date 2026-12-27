//! Shared simulation and pixel conversion. No OS calls are required for tests.
mod flight;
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
}
use Action::*;

pub const ACTIONS: [Action; 6] = [Idle, Drag, Fall, Sit, Walk, Special];
pub const FRAMES: [usize; 6] = [24, 12, 8, 24, 10, 30];
pub const SCALE: i32 = 2;
pub const SIZE: i32 = 64 * SCALE;
const SEAT: i32 = 50 * SCALE;
const FEET: i32 = 60 * SCALE;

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
    roaming: bool,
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
            roaming: true,
            hops: 0,
            walks: 0,
        };
        p.ground(area);
        p
    }
    fn enter(&mut self, action: Action) {
        self.action = action;
        self.age = 0.;
        if !matches!(action, Sit | Special) {
            self.seat = None
        }
    }
    pub fn frame(&self) -> usize {
        (self.age * 10.) as usize % FRAMES[self.action as usize]
    }
    pub fn pos(&self) -> (i32, i32) {
        (self.x.round() as i32, self.y.round() as i32)
    }
    pub fn roaming(&self) -> bool {
        self.roaming
    }
    pub fn set_roaming(&mut self, on: bool) {
        self.roaming = on;
        self.perched_for = 0.;
        self.next_trick = 5.;
        if !on && self.action == Walk {
            self.enter(Idle)
        }
    }
    pub fn needs_windows(&self) -> bool {
        self.seat.is_some()
            || self.action == Fall
            || (self.roaming && self.action == Idle && self.age >= 5.75)
    }
    fn constrain(&mut self, a: Area) {
        self.x = self
            .x
            .clamp(a.left as f64, (a.right - SIZE).max(a.left) as f64);
        self.y = self
            .y
            .clamp(a.top as f64, (a.bottom - FEET).max(a.top) as f64)
    }
    pub fn ground(&mut self, a: Area) {
        self.hops = 0;
        self.enter(Idle);
        self.y = (a.bottom - FEET) as f64;
        self.constrain(a)
    }
    pub fn special(&mut self, a: Area) {
        if self.seat.is_some() {
            if self.action == Sit {
                self.y -= (FEET - SEAT) as f64;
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
            self.launch(v, flight::Goal::Any)
        }
    }
    fn follow(&mut self, a: Area, windows: &[Surface], perch: Perch) -> bool {
        let Some((i, w)) = windows.iter().enumerate().find(|(_, w)| w.id == perch.id) else {
            return false;
        };
        let center = w.bounds.left + perch.offset;
        let edge = w.bounds.top;
        if center < a.left + SIZE / 2
            || center > a.right - SIZE / 2
            || edge < a.top + SEAT
            || edge > a.bottom - FEET + SEAT
            || !Self::visible(windows, i, center)
        {
            return false;
        }
        self.x = (center - SIZE / 2) as f64;
        self.y = (edge - if self.action == Special { FEET } else { SEAT }).max(a.top) as f64;
        true
    }
    pub fn tick(&mut self, dt: f64, a: Area, windows: &[Surface]) {
        self.age += dt;
        if let Some(perch) = self.seat {
            if self.action == Special && self.age >= 3. {
                self.enter(Sit)
            }
            if !self.follow(a, windows, perch) {
                self.launch((0., 0.), flight::Goal::Any);
                return;
            }
            self.perched_for += dt;
            if self.roaming && self.action == Sit {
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
            Idle | Special | Walk => {
                self.y = (a.bottom - FEET) as f64;
                match self.action {
                    Idle if self.roaming && self.age >= 6. => {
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
                        self.x += if self.right { 90. * dt } else { -90. * dt };
                        if self.x <= a.left as f64 {
                            self.right = true
                        }
                        if self.x >= (a.right - SIZE) as f64 {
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
