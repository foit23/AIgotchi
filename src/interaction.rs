use crate::{Action, Pet, SIZE};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

type Point = (i32, i32);
#[derive(Default)]
pub struct Throw {
    samples: VecDeque<(Instant, Point)>,
}
impl Throw {
    pub fn start(&mut self, at: Instant, p: Point) {
        self.samples.clear();
        self.sample(at, p)
    }
    pub fn sample(&mut self, at: Instant, p: Point) {
        while self
            .samples
            .front()
            .is_some_and(|(t, _)| at.duration_since(*t) > Duration::from_millis(95))
        {
            self.samples.pop_front();
        }
        if self.samples.back().is_none_or(|&(_, last)| last != p) {
            self.samples.push_back((at, p))
        }
    }
    pub fn finish(&mut self, at: Instant, p: Point) -> (f64, f64) {
        self.sample(at, p);
        let Some(&(time, (x, y))) = self.samples.front() else {
            return (0., 0.);
        };
        let dt = at.duration_since(time).as_secs_f64().max(0.016);
        let vx = (p.0 - x) as f64 / dt;
        let vy = (p.1 - y) as f64 / dt;
        if vx.hypot(vy) < 220. || (p.0 - x).abs() + (p.1 - y).abs() < 9 {
            return (0., 0.);
        }
        (vx * 0.78, (vy * 0.78).clamp(-1600., 1600.))
    }
}

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub struct Expression {
    pub gaze: Option<(i32, i32)>,
    pub heart: Option<u8>,
}

#[derive(Default)]
pub struct Attention {
    last: Option<(Instant, i32)>,
    direction: i32,
    turns: u8,
    pet_at: Option<Instant>,
}
impl Attention {
    // Count deliberate direction changes over the upper part of the sprite.
    pub fn stroke(&mut self, at: Instant, pet: &Pet, point: Point) {
        let (x, y) = pet.pos();
        let x = (point.0 - x) * SIZE / pet.side();
        let y = (point.1 - y) * SIZE / pet.side();
        if !matches!(pet.action, Action::Idle | Action::Sit | Action::Sleep)
            || !(8..SIZE - 8).contains(&x)
            || !(4..88).contains(&y)
        {
            self.last = None;
            return;
        }
        let Some((_, prev)) = self
            .last
            .filter(|(t, _)| at.duration_since(*t) < Duration::from_millis(550))
        else {
            self.turns = 0;
            self.direction = 0;
            self.last = Some((at, x));
            return;
        };
        let diff = x - prev;
        if diff.abs() < 12 {
            return;
        }
        if self.direction == -diff.signum() {
            self.turns += 1
        }
        self.direction = diff.signum();
        self.last = Some((at, x));
        if self.turns >= 2 {
            self.pet_at = Some(at);
            self.turns = 0;
        }
    }
    pub fn stroked(&self, at: Instant) -> bool {
        self.pet_at == Some(at)
    }
    pub fn expression(&self, at: Instant, pet: &Pet, point: Point) -> Expression {
        if !matches!(pet.action, Action::Idle | Action::Sit) {
            return Expression::default();
        }
        let (x, y) = pet.pos();
        let dx = point.0 - x - pet.side() / 2;
        let dy = point.1 - y - pet.side() * 27 / 64;
        let gaze = if dx.abs() < 480 && dy.abs() < 360 {
            Some(((dx / 24).clamp(-2, 2), (dy / 24).clamp(-1, 1)))
        } else {
            None
        };
        let heart = self
            .pet_at
            .map(|t| at.duration_since(t).as_millis() / 80)
            .filter(|n| *n < 13)
            .map(|n| n as u8);
        Expression { gaze, heart }
    }
}
