use aigotchi::{
    preferences::Preferences,
    sprites::{Sprites, PETS},
    Action::*,
    Area, Pet, Surface, ACTIONS, FRAMES, SIZE,
};
const SCREEN: Area = Area {
    left: 0,
    top: 0,
    right: 1280,
    bottom: 720,
};
fn ledge(id: usize, x: i32, y: i32) -> Surface {
    Surface {
        id,
        bounds: Area {
            left: x,
            top: y,
            right: x + 500,
            bottom: y + 200,
        },
    }
}
fn falling() -> Pet {
    let mut pet = Pet::new(SCREEN);
    let (x, y) = pet.pos();
    pet.grab((x + 10, y + 20));
    pet.drag((210, 60), SCREEN);
    assert_eq!(pet.pos(), (200, 40));
    pet.release();
    pet
}
#[test]
fn catches_first_ledge_even_on_a_slow_tick() {
    let mut p = falling();
    let windows = [ledge(1, 150, 310), ledge(2, 100, 250)];
    for _ in 0..4 {
        p.tick(0.15, SCREEN, &windows)
    }
    assert_eq!(p.action, Sit);
    assert_eq!(p.pos(), (200, 150));
}
#[test]
fn hidden_ledge_is_not_a_platform() {
    let mut p = falling();
    for _ in 0..12 {
        p.tick(0.1, SCREEN, &[ledge(2, 180, 90), ledge(1, 100, 250)])
    }
    assert_eq!(p.action, Idle);
    assert_eq!(p.pos().1, 600)
}
#[test]
fn follows_then_drops_when_window_disappears() {
    let mut p = falling();
    for _ in 0..30 {
        p.tick(0.02, SCREEN, &[ledge(9, 150, 300)])
    }
    assert_eq!(p.action, Sit);
    p.tick(0.05, SCREEN, &[ledge(9, 240, 310)]);
    assert_eq!(p.pos(), (290, 210));
    p.tick(0.05, SCREEN, &[]);
    assert_eq!(p.action, Fall);
    for _ in 0..80 {
        p.tick(0.015, SCREEN, &[])
    }
    assert_eq!(p.action, Idle);
    assert_eq!(p.pos().1, 600);
}
#[test]
fn walk_reverses_at_both_sides() {
    let mut p = Pet::new(SCREEN);
    let mut visited = [false; 2];
    for _ in 0..7000 {
        p.tick(0.02, SCREEN, &[]);
        let x = p.pos().0;
        assert!((0..=1280 - SIZE).contains(&x));
        if x == 0 {
            visited[0] = true
        }
        if x == 1280 - SIZE {
            visited[1] = true
        }
    }
    assert_eq!(visited, [true, true]);
}
#[test]
fn special_runs_once() {
    let mut p = Pet::new(SCREEN);
    p.special(SCREEN);
    p.tick(2.95, SCREEN, &[]);
    assert_eq!(p.action, Special);
    assert_eq!(p.frame(), 29);
    p.tick(0.1, SCREEN, &[]);
    assert_eq!(p.action, Idle);
    assert_eq!(p.frame(), 0);
}
#[test]
fn checks_all_864_frames_and_right_facing_strips() {
    let mut buf = vec![0; (SIZE * SIZE * 4) as usize];
    for pet in &PETS {
        let sprite = Sprites::load(pet).unwrap();
        for action in ACTIONS {
            for frame in 0..FRAMES[action as usize] {
                for &right in if action == Walk {
                    &[false, true][..]
                } else {
                    &[false][..]
                } {
                    sprite.render(action, frame, right, &mut buf);
                    let pixels = buf.as_chunks::<4>().0.iter().filter(|px| px[3] > 0).count();
                    assert!(
                        pixels > 100 && pixels < (SIZE * SIZE) as usize,
                        "{} {action:?} {frame}",
                        pet.name
                    );
                }
            }
        }
    }
}

fn simulate(p: &mut Pet, frames: usize, windows: &[Surface]) {
    for _ in 0..frames {
        let active = if p.needs_windows() { windows } else { &[] };
        p.tick(0.02, SCREEN, active)
    }
}

#[test]
fn jumps_sits_performs_and_follows_a_moving_window() {
    let mut p = Pet::new(SCREEN);
    let mut window = ledge(42, 500, 310);
    simulate(&mut p, 315, &[window]);
    assert_eq!(p.action, Fall);
    assert!(p.y < 500.);
    simulate(&mut p, 85, &[window]);
    assert_eq!(p.action, Sit);
    let (x, y) = p.pos();
    assert_eq!(y, 210);
    assert!(x >= 500 && x + SIZE <= 1000 - 122);
    simulate(&mut p, 225, &[window]);
    assert_eq!(p.action, Special);
    assert_eq!(p.pos(), (x, 190));
    window.bounds = ledge(42, 510, 330).bounds;
    simulate(&mut p, 1, &[window]);
    assert_eq!(p.pos(), (x + 10, 210));
    simulate(&mut p, 150, &[window]);
    assert_eq!(p.action, Sit);
    assert_eq!(p.pos(), (x + 10, 230));
    p.special(SCREEN);
    simulate(&mut p, 1, &[]);
    assert_eq!(p.action, Fall);
}
#[test]
fn jumps_between_two_windows_and_returns_to_floor() {
    let mut p = Pet::new(SCREEN);
    let windows = [ledge(17, 100, 200), ledge(22, 700, 390)];
    p.jump(SCREEN, &windows);
    simulate(&mut p, 100, &windows);
    assert_eq!(p.pos().1, 290);
    simulate(&mut p, 960, &windows);
    assert_eq!(p.action, Sit);
    assert_eq!(p.pos().1, 100);
    simulate(&mut p, 1000, &windows);
    assert_eq!(p.action, Idle);
    assert_eq!(p.pos().1, 600);
}
#[test]
fn avoids_covered_targets_and_can_disable_roaming() {
    let mut p = Pet::new(SCREEN);
    let windows = [ledge(1, 500, 90), ledge(2, 500, 240)];
    simulate(&mut p, 310, &windows);
    assert_eq!(p.action, Walk);
    p.set_roaming(false);
    let x = p.pos();
    simulate(&mut p, 1500, &windows[1..]);
    assert_eq!(p.action, Idle);
    assert_eq!(p.pos(), x);
    p.jump(SCREEN, &windows[1..]);
    simulate(&mut p, 1500, &windows[1..]);
    assert_eq!(p.action, Sit);
}
#[test]
fn jump_target_closing_in_midair_is_safe() {
    let mut p = Pet::new(SCREEN);
    let windows = [ledge(1, 520, 240)];
    p.jump(SCREEN, &windows);
    simulate(&mut p, 15, &windows);
    assert!(p.y < 600.);
    simulate(&mut p, 125, &[]);
    assert_eq!(p.action, Idle);
    assert_eq!(p.pos().1, 600);
}
#[test]
fn toss_bounces_and_stays_on_screen() {
    let mut p = Pet::new(SCREEN);
    p.grab(p.pos());
    p.drag((1130, 330), SCREEN);
    p.toss((1200., -800.));
    simulate(&mut p, 5, &[]);
    assert!(!p.right);
    assert!(p.x < 1130. && p.y < 330.);
    for _ in 0..60 {
        p.tick(0.05, SCREEN, &[]);
        assert!((0.0..=1152.).contains(&p.x) && (0.0..=600.).contains(&p.y));
    }
    assert_eq!(p.action, Idle)
}
#[test]
fn gesture_distinguishes_flick_from_pause() {
    use aigotchi::interaction::Throw;
    use std::time::{Duration, Instant};
    let t = Instant::now();
    let mut m = Throw::default();
    m.start(t, (0, 0));
    m.sample(t + Duration::from_millis(32), (60, 0));
    let (vx, vy) = m.finish(t + Duration::from_millis(41), (70, 0));
    assert!(vx > 1000.);
    assert_eq!(vy, 0.);
    assert_eq!(m.finish(t + Duration::from_millis(160), (70, 0)), (0., 0.));
}
#[test]
fn strokes_produce_a_temporary_heart() {
    use aigotchi::interaction::Attention;
    use std::time::{Duration, Instant};
    let t = Instant::now();
    let pet = Pet::new(SCREEN);
    let mut hand = Attention::default();
    let (x, y) = pet.pos();
    for (i, k) in [36, 75, 38, 72].into_iter().enumerate() {
        let at = t + Duration::from_millis(i as u64 * 40);
        hand.stroke(at, &pet, (x + k, y + 44));
        assert_eq!(
            hand.expression(at, &pet, (x + k, y + 44)).heart.is_some(),
            i == 3
        );
    }
    assert_eq!(
        hand.expression(t + Duration::from_secs(2), &pet, (x + 6, y + 44))
            .heart,
        None
    );
}
#[test]
fn attention_overlays_preserve_transparency_and_animate_all_characters() {
    use aigotchi::interaction::Expression;
    let mut buf = vec![0; (SIZE * SIZE * 4) as usize];
    for p in &PETS {
        let sprite = Sprites::load(p).unwrap();
        for action in [Idle, Sit] {
            sprite.render(action, 0, false, &mut buf);
            let mut left = buf.clone();
            let mut right = buf.clone();
            sprite.expression(
                action,
                Expression {
                    gaze: Some((-2, 0)),
                    heart: None,
                },
                &mut left,
            );
            sprite.expression(
                action,
                Expression {
                    gaze: Some((2, 0)),
                    heart: None,
                },
                &mut right,
            );
            assert!(left != right, "{} {action:?}", p.name);
            assert!(left
                .iter()
                .skip(3)
                .step_by(4)
                .eq(buf.iter().skip(3).step_by(4)));
            let mut happy = buf.clone();
            sprite.expression(
                action,
                Expression {
                    gaze: None,
                    heart: Some(4),
                },
                &mut happy,
            );
            assert!(happy != buf);
        }
    }
}

#[test]
fn sleep_threshold_and_waking_up_do_not_require_roaming() {
    let mut p = Pet::new(SCREEN);
    p.set_roaming(false);
    p.observe(Some(299_999), 12);
    assert_eq!(p.action, Idle);
    p.observe(Some(300_000), 12);
    assert_eq!(p.action, Sleep);
    p.observe(None, 12);
    simulate(&mut p, 600, &[]);
    assert_eq!(p.action, Sleep);
    p.observe(Some(120), 12);
    assert_eq!(p.action, Wake);
    simulate(&mut p, 55, &[]);
    assert_eq!(p.action, Wake);
    simulate(&mut p, 6, &[]);
    assert_eq!(p.action, Idle);
}

#[test]
fn manual_sleep_and_disabled_automatic_wake_ignore_other_apps() {
    let mut p = Pet::new(SCREEN);
    p.configure(
        Preferences {
            sleep: 0,
            ..Default::default()
        },
        SCREEN,
    );
    p.observe(Some(3_600_000), 0);
    assert_eq!(p.action, Idle);
    p.sleep(true);
    p.observe(Some(0), 0);
    simulate(&mut p, 4000, &[]);
    assert_eq!(p.action, Sleep);
    p.wake();
    simulate(&mut p, 61, &[]);
    p.configure(
        Preferences {
            sleep: 1,
            wake_on_input: false,
            ..Default::default()
        },
        SCREEN,
    );
    p.observe(Some(60_000), 9);
    p.observe(Some(0), 9);
    assert_eq!(p.action, Sleep);
    p.configure(
        Preferences {
            sleep: 0,
            ..Default::default()
        },
        SCREEN,
    );
    assert_eq!(p.action, Wake);
}

#[test]
fn sleeping_on_a_window_preserves_anchor_and_suspends_jumps() {
    let mut p = falling();
    p.observe(Some(900_000), 23);
    p.sleep(true);
    assert_eq!(p.action, Fall);
    simulate(&mut p, 50, &[ledge(9, 150, 300)]);
    assert_eq!(p.action, Sit);
    p.sleep(true);
    let window = ledge(9, 240, 310);
    simulate(&mut p, 2000, &[window]);
    assert_eq!(p.action, Sleep);
    assert_eq!(p.pos(), (290, 190));
    p.wake();
    simulate(&mut p, 65, &[window]);
    assert_eq!(p.action, Sit);
    assert_eq!(p.pos(), (290, 210));
    p.sleep(true);
    simulate(&mut p, 1, &[]);
    assert_eq!(p.action, Fall);
    simulate(&mut p, 50, &[]);
    assert_eq!(p.action, Idle);
}

#[test]
fn night_mode_slows_activity_only_during_local_night() {
    for (hour, enabled, expected) in [
        (7, true, Idle),
        (8, true, Walk),
        (21, true, Walk),
        (22, true, Idle),
        (23, false, Walk),
    ] {
        let mut p = Pet::new(SCREEN);
        p.configure(
            Preferences {
                quiet_night: enabled,
                ..Default::default()
            },
            SCREEN,
        );
        p.observe(Some(0), hour);
        simulate(&mut p, 315, &[]);
        assert_eq!(p.action, expected, "hour {hour}");
    }
}

#[test]
fn settings_round_trip_and_keep_previous_versions_character_and_roam() {
    let legacy = Preferences::load("Qwen", false, "");
    assert_eq!(
        legacy,
        Preferences {
            pet: 4,
            roam: false,
            ..Default::default()
        }
    );
    let updated = Preferences {
        scale: 3,
        speed: 2,
        activity: 0,
        gravity: 2,
        power: 0,
        opacity: 4,
        sleep: 6,
        monitor: 1,
        wake_on_input: false,
        quiet_night: false,
        hide_fullscreen: false,
        sound: true,
        ..legacy
    };
    assert_eq!(
        Preferences::load("Qwen", false, &updated.serialize()),
        updated
    );
    assert_eq!(
        Preferences::load("unknown", true, "10,xx,3,7,-4,5,11,999,2,2,x,7"),
        Preferences::default()
    );
}

#[test]
fn sleeping_pet_resizes_and_follows_monitor_choice() {
    let mut p = Pet::new(SCREEN);
    p.sleep(true);
    let monitor = Area {
        left: -1920,
        top: -240,
        right: 0,
        bottom: 800,
    };
    for scale in 0..4 {
        p.configure(
            Preferences {
                monitor: 1,
                scale,
                ..Default::default()
            },
            monitor,
        );
        p.observe(Some(0), 14);
        p.tick(0.1, monitor, &[]);
        assert_eq!(p.action, Sleep);
        assert!(p.pos().0 >= monitor.left && p.pos().0 + p.side() <= 0);
        assert_eq!(p.pos().1, 800 - 60 * (scale as i32 + 1));
    }
}

#[test]
fn stroke_to_wake_works_at_every_scale() {
    use aigotchi::interaction::Attention;
    use std::time::{Duration, Instant};
    for scale in 0..4 {
        let mut p = Pet::new(SCREEN);
        p.configure(
            Preferences {
                scale,
                ..Default::default()
            },
            SCREEN,
        );
        p.sleep(true);
        let mut hand = Attention::default();
        let start = Instant::now();
        let (x, y) = p.pos();
        let ratio = scale as i32 + 1;
        for (i, k) in [20, 39, 20, 39].into_iter().enumerate() {
            let at = start + Duration::from_millis(i as u64 * 40);
            hand.stroke(at, &p, (x + k * ratio, y + 37 * ratio));
            assert_eq!(hand.stroked(at), i == 3);
        }
    }
}

#[test]
fn every_size_and_gravity_can_reach_a_ledge() {
    for scale in 0..4 {
        for gravity in 0..3 {
            let mut p = Pet::new(SCREEN);
            p.configure(
                Preferences {
                    scale,
                    gravity,
                    ..Default::default()
                },
                SCREEN,
            );
            let windows = [ledge(99, 580, 350)];
            p.jump(SCREEN, &windows);
            simulate(&mut p, 100, &windows);
            assert_eq!(p.action, Sit);
            assert_eq!(p.pos().1, 350 - 50 * (scale as i32 + 1));
        }
    }
}
