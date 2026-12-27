use crate::{Action, SCALE, SIZE};
use std::io::Cursor;

pub struct Character {
    pub name: &'static str,
    atlas: &'static [u8],
    right: &'static [u8],
    rest: &'static [u8],
}
macro_rules! character {
    ($name:literal) => {
        Character {
            name: $name,
            rest: include_bytes!(concat!("../assets/", $name, "/rest.png")),
            atlas: include_bytes!(concat!("../assets/", $name, "/atlas.png")),
            right: include_bytes!(concat!("../assets/", $name, "/walk_right.png")),
        }
    };
}
pub const PETS: [Character; 6] = [
    character!("ChatGPT"),
    character!("Claude"),
    character!("Gemini"),
    character!("DeepSeek"),
    character!("Qwen"),
    character!("Grok"),
];
pub struct Sprites {
    name: &'static str,
    atlas: Vec<u8>,
    right: Vec<u8>,
    rest: Vec<u8>,
}
fn decode(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut png = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    if png.info().width != width
        || png.info().height != height
        || png.info().color_type != png::ColorType::Rgba
        || png.info().bit_depth != png::BitDepth::Eight
    {
        return Err("Invalid RGBA atlas dimensions or format".into());
    }
    let mut buf = vec![0; png.output_buffer_size()];
    png.next_frame(&mut buf).map_err(|e| e.to_string())?;
    // UpdateLayeredWindow expects premultiplied BGRA, with rows from the top.
    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        let alpha = px[3] as u16;
        for ch in &mut px[..3] {
            *ch = ((*ch as u16 * alpha + 127) / 255) as u8
        }
    }
    Ok(buf)
}
impl Sprites {
    pub fn load(p: &Character) -> Result<Self, String> {
        Ok(Self {
            name: p.name,
            atlas: decode(p.atlas, 1920, 384)?,
            right: decode(p.right, 640, 64)?,
            rest: decode(p.rest, 1536, 128)?,
        })
    }
    pub fn render(&self, action: Action, index: usize, right: bool, dst: &mut [u8]) {
        let (source, width, row) = if matches!(action, Action::Sleep | Action::Wake) {
            (&self.rest, 1536, usize::from(action == Action::Wake))
        } else if action == Action::Walk && right {
            (&self.right, 640, 0)
        } else {
            (&self.atlas, 1920, action as usize)
        };
        let size = SIZE as usize;
        for (y, line) in dst.chunks_exact_mut(4 * size).enumerate() {
            let start = ((row * 64 + y / SCALE as usize) * width + index * 64) * 4;
            for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let k = start + x / SCALE as usize * 4;
                pixel.copy_from_slice(&source[k..k + 4])
            }
        }
    }
}

fn at(x: usize, y: usize) -> usize {
    (y * SCALE as usize * SIZE as usize + x * SCALE as usize) * 4
}
fn paint(dst: &mut [u8], x: usize, y: usize, color: u32) {
    let offset = at(x, y);
    for v in 0..SCALE as usize {
        for u in 0..SCALE as usize {
            let index = offset + (v * SIZE as usize + u) * 4;
            dst[index..index + 4].copy_from_slice(&color.to_le_bytes());
        }
    }
}
impl Sprites {
    // Move only eye pixels. Preserve eyelid frames and the original face palette.
    pub fn expression(&self, action: Action, e: crate::interaction::Expression, dst: &mut [u8]) {
        if !matches!(action, Action::Idle | Action::Sit) {
            return;
        }
        if let Some((dx, dy)) = e.gaze {
            let (ink, left, right, center) = match self.name {
                "ChatGPT" => (0xff78e0a9u32, 0xff071f26, 0xff071f26, 31),
                "Claude" => (0xff0e0a09, 0xffcf7454, 0xffcf7454, 31),
                "Gemini" => (0xff0c0b21, 0xff51abfb, 0xff7475f6, 31),
                "DeepSeek" => (0xff081027, 0xff2e57f9, 0xff2e57f9, 16),
                "Qwen" => (0xff13082a, 0xff8846cb, 0xff8846cb, 24),
                _ => (0xffffffff, 0xff11121b, 0xff11121b, 19),
            };
            let (mut x0, mut x1, mut y0, mut y1) = (64, 0, 64, 0);
            let (xs, ys) = if self.name == "ChatGPT" {
                (
                    20..44,
                    if action == Action::Sit {
                        12..22
                    } else {
                        18..28
                    },
                )
            } else {
                (2..56, 8..44)
            };
            let mut eyes = Vec::with_capacity(64);
            for y in ys {
                for x in xs.clone() {
                    let p = at(x, y);
                    if dst[p..p + 4] == ink.to_le_bytes() {
                        x0 = x0.min(x);
                        x1 = x1.max(x);
                        y0 = y0.min(y);
                        y1 = y1.max(y);
                        eyes.push((x, y));
                    }
                }
            }
            if y1 > y0 + 2 {
                let shift = if self.name == "Grok" {
                    dx.signum()
                } else {
                    center + dx - ((x0 + x1) / 2) as i32
                };
                for &(x, y) in &eyes {
                    paint(dst, x, y, if x < 31 { left } else { right })
                }
                for (x, y) in eyes {
                    let x = (x as i32 + shift).clamp(0, 63) as usize;
                    let y = (y as i32 + dy).clamp(0, 63) as usize;
                    let p = at(x, y);
                    if dst[p..p + 4] == left.to_le_bytes() || dst[p..p + 4] == right.to_le_bytes() {
                        paint(dst, x, y, ink)
                    }
                }
            }
        }
        if let Some(frame) = e.heart {
            let base = 15usize.saturating_sub(frame as usize);
            for (j, row) in [
                ".##.##.", "#######", "#######", ".#####.", "..###..", "...#...",
            ]
            .iter()
            .enumerate()
            {
                for (k, v) in row.bytes().enumerate() {
                    if v == b'#' {
                        paint(dst, 53 + k, base + j, 0xffff618b)
                    }
                }
            }
        }
    }
}
