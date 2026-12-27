use crate::{Action, Area, Perch, Pet, Surface};

#[derive(Default, Clone, Copy)]
pub(super) enum Goal {
    #[default]
    Any,
    Window(usize),
    Floor,
}
#[derive(Default)]
pub(super) struct Flight {
    vx: f64,
    vy: f64,
    goal: Goal,
}

impl Pet {
    // EnumWindows delivers surfaces front to back.
    pub(super) fn visible(windows: &[Surface], index: usize, x: i32) -> bool {
        let b = windows[index].bounds;
        x >= b.left
            && x < b.right
            && !windows[..index].iter().any(|w| {
                let r = w.bounds;
                x >= r.left && x < r.right && b.top >= r.top && b.top < r.bottom
            })
    }
    pub(super) fn launch(&mut self, (vx, vy): (f64, f64), goal: Goal) {
        self.enter(Action::Fall);
        self.flight = Flight {
            vx: vx.clamp(-1650., 1650.),
            vy: vy.clamp(-3200., 1900.),
            goal,
        };
        if vx.abs() > 1. {
            self.right = vx > 0.
        }
    }
    // Compute the initial velocity for a parabola through the selected ledge.
    fn arc(&mut self, a: Area, x: i32, y: i32, goal: Goal) -> bool {
        let top = (self.y.min(y as f64) - 100.).max(a.top as f64);
        let up = (2. * (self.y - top).max(0.) / self.gravity()).sqrt();
        let down = (2. * (y as f64 - top).max(0.) / self.gravity()).sqrt();
        let vx = (x as f64 - self.x) / (up + down).max(0.01);
        if vx.abs() > 1600. || up * self.gravity() > 3200. || up + down < 0.08 {
            return false;
        }
        self.launch((vx, -up * self.gravity()), goal);
        true
    }
    pub(super) fn try_window(&mut self, a: Area, windows: &[Surface]) -> bool {
        let mut candidates = Vec::new();
        for (i, w) in windows.iter().enumerate() {
            if self.seat.is_some_and(|p| p.id == w.id) {
                continue;
            }
            let r = w.bounds;
            // Leave the caption buttons free and stay clear of both screen edges.
            if r.top < a.top + self.feet() + 4 || r.top > a.bottom - 60 || r.bottom - r.top < 96 {
                continue;
            }
            let left = (r.left + self.side() / 2).max(a.left + self.side() / 2);
            let right = (r.right - 122 - self.side() / 2).min(a.right - self.side() / 2);
            if right < left {
                continue;
            }
            for center in (left..=right).step_by(32) {
                if [center - self.ledge() / 2, center, center + self.ledge() / 2]
                    .iter()
                    .all(|&x| Self::visible(windows, i, x))
                {
                    let x = center - self.side() / 2;
                    let distance = (x - self.pos().0).abs();
                    candidates.push((distance, i, x));
                }
            }
        }
        candidates.sort_unstable();
        for (_, i, x) in candidates {
            let w = windows[i];
            if self.arc(a, x, w.bounds.top - self.ledge(), Goal::Window(w.id)) {
                self.hops = self.hops.wrapping_add(1);
                return true;
            }
        }
        false
    }
    pub fn jump(&mut self, a: Area, windows: &[Surface]) {
        if self.seat.is_some() && self.hops >= 2 {
            self.hops = 0
        } else if self.try_window(a, windows) {
            return;
        }
        self.hops = 0;
        let dx = if self.x < (a.left + a.right - self.side()) as f64 * 0.5 {
            180
        } else {
            -180
        };
        let x = (self.pos().0 + dx).clamp(a.left, (a.right - self.side()).max(a.left));
        if !self.arc(a, x, a.bottom - self.feet(), Goal::Floor) {
            self.launch((0., 0.), Goal::Floor)
        }
    }
    pub(super) fn fly(&mut self, dt: f64, a: Area, windows: &[Surface]) {
        // Substeps limit travel per collision test even after a delayed desktop timer.
        let mut remaining = dt;
        let side = self.side();
        let feet = self.feet();
        let seat = self.ledge();
        let gravity = self.gravity();
        while remaining > 0. {
            let step = remaining.min(1. / 120.);
            remaining -= step;
            let f = &mut self.flight;
            let start = self.y + seat as f64;
            let x0 = self.x;
            self.x += f.vx * step;
            self.y += f.vy * step + 0.5 * gravity * step * step;
            f.vy = (f.vy + gravity * step).min(3600.);
            if self.x < a.left as f64 || self.x > (a.right - side) as f64 {
                self.x = self
                    .x
                    .clamp(a.left as f64, (a.right - side).max(a.left) as f64);
                f.vx *= -0.55;
                self.right = f.vx > 0.;
            }
            if self.y < a.top as f64 {
                self.y = a.top as f64;
                f.vy = f.vy.abs() * 0.22
            }
            if let Goal::Window(id) = f.goal {
                if !windows.iter().any(|w| w.id == id) {
                    f.goal = Goal::Any
                }
            }
            let end = self.y + seat as f64;
            if end > start && !matches!(f.goal, Goal::Floor) {
                let hit = windows
                    .iter()
                    .enumerate()
                    .filter_map(|(i, w)| {
                        let line = w.bounds.top;
                        if matches!(f.goal, Goal::Window(id) if id!=w.id)
                            || line > a.bottom - feet + seat
                            || (line as f64) < start
                            || line as f64 > end
                        {
                            return None;
                        }
                        let fraction = (line as f64 - start) / (end - start);
                        let center = (x0 + (self.x - x0) * fraction).round() as i32 + side / 2;
                        Self::visible(windows, i, center).then_some((line, center, w))
                    })
                    .min_by_key(|(line, _, _)| *line);
                if let Some((line, center, w)) = hit {
                    self.enter(Action::Sit);
                    self.seat = Some(Perch {
                        id: w.id,
                        offset: center - w.bounds.left,
                    });
                    self.perched_for = 0.;
                    self.next_trick = 5.;
                    self.x = (center - side / 2) as f64;
                    self.y = (line - seat) as f64;
                    return;
                }
            }
            if self.y >= (a.bottom - feet) as f64 && f.vy >= 0. {
                self.ground(a);
                return;
            }
        }
    }
}
