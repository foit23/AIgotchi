//! Shared simulation and pixel conversion. No OS calls are required for tests.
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

pub struct Pet {
    pub x: f64,
    pub y: f64,
    pub action: Action,
    pub right: bool,
    age: f64,
    vy: f64,
    seat: Option<(usize, i32)>,
    grab: (i32, i32),
}

impl Pet {
    pub fn new(area: Area) -> Self {
        let mut p = Self {
            x: (area.right - SIZE - 60) as f64,
            y: 0.,
            action: Idle,
            right: false,
            age: 0.,
            vy: 0.,
            seat: None,
            grab: (0, 0),
        };
        p.ground(area);
        p
    }
    fn enter(&mut self, action: Action) {
        self.action = action;
        self.age = 0.;
        self.vy = 0.;
        if action != Sit {
            self.seat = None
        }
    }
    pub fn frame(&self) -> usize {
        (self.age * 10.) as usize % FRAMES[self.action as usize]
    }
    pub fn pos(&self) -> (i32, i32) {
        (self.x.round() as i32, self.y.round() as i32)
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
        self.enter(Idle);
        self.y = (a.bottom - FEET) as f64;
        self.constrain(a)
    }
    pub fn special(&mut self, a: Area) {
        self.ground(a);
        self.enter(Special)
    }
    pub fn grab(&mut self, mouse: (i32, i32)) {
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
        if self.action == Drag {
            self.enter(Fall)
        }
    }

    // Surfaces arrive front to back. Ignore a ledge hidden under another window.
    fn visible(windows: &[Surface], index: usize, x: i32) -> bool {
        let b = windows[index].bounds;
        x >= b.left
            && x < b.right
            && !windows[..index].iter().any(|w| {
                let r = w.bounds;
                x >= r.left && x < r.right && b.top >= r.top && b.top < r.bottom
            })
    }
    pub fn tick(&mut self, dt: f64, a: Area, windows: &[Surface]) {
        self.age += dt;
        let floor = (a.bottom - FEET) as f64;
        match self.action {
            Drag => {}
            Fall => {
                let start = self.y + SEAT as f64;
                self.vy = (self.vy + 1800. * dt).min(1450.);
                self.y += self.vy * dt;
                let x = self.pos().0 + SIZE / 2;
                let landing = windows
                    .iter()
                    .enumerate()
                    .filter(|(index, w)| {
                        let line = w.bounds.top as f64;
                        line >= start
                            && line <= self.y + SEAT as f64
                            && line <= floor + SEAT as f64
                            && Self::visible(windows, *index, x)
                    })
                    .min_by_key(|(_, w)| w.bounds.top);
                if let Some((_, w)) = landing {
                    self.enter(Sit);
                    self.seat = Some((w.id, x - w.bounds.left));
                    self.y = (w.bounds.top - SEAT) as f64
                } else if self.y >= floor {
                    self.ground(a)
                }
            }
            Sit => {
                if let Some((id, dx)) = self.seat {
                    if let Some((i, w)) = windows.iter().enumerate().find(|(_, w)| w.id == id) {
                        let x = w.bounds.left + dx;
                        let top = w.bounds.top - SEAT;
                        if x >= a.left + SIZE / 2
                            && x <= a.right - SIZE / 2
                            && top >= a.top
                            && top <= a.bottom - FEET
                            && Self::visible(windows, i, x)
                        {
                            self.x = (x - SIZE / 2) as f64;
                            self.y = top as f64;
                            return;
                        }
                    }
                }
                self.enter(Fall)
            }
            Idle | Special | Walk => {
                self.y = floor;
                match self.action {
                    Idle if self.age >= 6. => self.enter(Walk),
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
        }
        self.constrain(a)
    }
}
