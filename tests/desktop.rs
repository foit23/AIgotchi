use aigotchi::{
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
fn checks_all_648_frames_and_right_facing_strips() {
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
