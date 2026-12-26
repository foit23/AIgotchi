use crate::{Action, SCALE, SIZE};
use std::io::Cursor;

pub struct Character {
    pub name: &'static str,
    atlas: &'static [u8],
    right: &'static [u8],
}
macro_rules! character {
    ($name:literal) => {
        Character {
            name: $name,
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
    atlas: Vec<u8>,
    right: Vec<u8>,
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
            atlas: decode(p.atlas, 1920, 384)?,
            right: decode(p.right, 640, 64)?,
        })
    }
    pub fn render(&self, action: Action, index: usize, right: bool, dst: &mut [u8]) {
        let (source, width, row) = if action == Action::Walk && right {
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
