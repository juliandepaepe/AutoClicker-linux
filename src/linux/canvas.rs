//! Draws the window into a plain pixel buffer: rounded boxes and text, all with smooth edges.
use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;

/// 0xRRGGBB
pub type Color = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn inset(&self, d: f32) -> Self {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
}

/// Positions and sizes are in window units; `scale` turns them into pixels.
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Blue, green, red, unused.
    pub pixels: Vec<u8>,
    scale: f32,
    font: Font,
    glyphs: HashMap<(char, u32), (Metrics, Vec<u8>)>,
}

impl Canvas {
    pub fn new(w: f32, h: f32, scale: f32) -> Result<Self, String> {
        let font = Font::from_bytes(include_bytes!("../../assets/DejaVuSans.ttf") as &[u8], FontSettings::default())?;
        let (width, height) = ((w * scale).round() as usize, (h * scale).round() as usize);
        Ok(Canvas { width, height, pixels: vec![0; width * height * 4], scale, font, glyphs: HashMap::new() })
    }

    pub fn clear(&mut self, c: Color) {
        let [b, g, r, _] = c.to_le_bytes();
        self.pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[b, g, r, 0xff]));
    }

    fn blend(&mut self, x: i32, y: i32, c: Color, alpha: f32) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height || alpha <= 0.0 {
            return;
        }
        let i = (y as usize * self.width + x as usize) * 4;
        let a = alpha.min(1.0);
        for (p, c) in self.pixels[i..i + 3].iter_mut().zip(c.to_le_bytes()) {
            *p = (*p as f32 + (c as f32 - *p as f32) * a).round() as u8;
        }
    }

    pub fn round_rect(&mut self, r: Rect, radius: f32, c: Color) {
        let k = self.scale;
        let (cx, cy) = ((r.x + r.w / 2.0) * k, (r.y + r.h / 2.0) * k);
        let radius = radius * k;
        let (hw, hh) = (r.w * k / 2.0 - radius, r.h * k / 2.0 - radius);
        for y in (r.y * k).floor() as i32..((r.y + r.h) * k).ceil() as i32 {
            for x in (r.x * k).floor() as i32..((r.x + r.w) * k).ceil() as i32 {
                let dx = ((x as f32 + 0.5 - cx).abs() - hw).max(0.0);
                let dy = ((y as f32 + 0.5 - cy).abs() - hh).max(0.0);
                self.blend(x, y, c, radius + 0.5 - dx.hypot(dy));
            }
        }
    }

    pub fn border(&mut self, r: Rect, radius: f32, line: Color, fill: Color, width: f32) {
        self.round_rect(r, radius, line);
        self.round_rect(r.inset(width), (radius - width).max(0.0), fill);
    }

    /// A small arrow, 7 units wide, pointing up or down.
    pub fn arrow(&mut self, cx: f32, cy: f32, up: bool, c: Color) {
        let k = self.scale;
        for y in 0..(4.0 * k) as i32 {
            let half = 3.5 * k - y as f32 * 3.5 / 4.0;
            let py = cy * k + if up { 2.0 * k - 1.0 - y as f32 } else { y as f32 - 2.0 * k };
            for x in (cx * k - half).floor() as i32..=(cx * k + half).ceil() as i32 {
                self.blend(x, py as i32, c, half + 0.5 - (x as f32 + 0.5 - cx * k).abs());
            }
        }
    }

    pub fn text_width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|c| self.font.metrics(c, size * self.scale).advance_width).sum::<f32>() / self.scale
    }

    /// Draws text with its middle at `cy`.
    pub fn text(&mut self, x: f32, cy: f32, text: &str, size: f32, c: Color) {
        let px = size * self.scale;
        let mut pen = (x * self.scale).round();
        let base = (cy * self.scale + px * 0.36).round() as i32;
        for ch in text.chars() {
            let key = (ch, px.to_bits());
            let (m, bitmap) = self.glyphs.remove(&key).unwrap_or_else(|| self.font.rasterize(ch, px));
            let (left, top) = (pen.round() as i32 + m.xmin, base - m.ymin - m.height as i32);
            for (i, a) in bitmap.iter().enumerate().filter(|(_, a)| **a > 0) {
                self.blend(left + (i % m.width) as i32, top + (i / m.width) as i32, c, *a as f32 / 255.0);
            }
            pen += m.advance_width;
            self.glyphs.insert(key, (m, bitmap));
        }
    }

    pub fn text_centered(&mut self, r: Rect, text: &str, size: f32, c: Color) {
        let w = self.text_width(text, size);
        self.text(r.x + (r.w - w) / 2.0, r.y + r.h / 2.0, text, size, c);
    }
}

/// The app icon as _NET_WM_ICON data: width, height and ARGB pixels. The same drawing as packaging/autoclicker.svg.
pub fn icon(size: u32) -> Vec<u32> {
    const ARROW: [(f32, f32); 7] = [(14., 10.), (14., 44.), (23., 36.), (29., 50.), (35., 47.), (29., 33.), (41., 33.)];
    let inside = |x: f32, y: f32| {
        let mut odd = false;
        for i in 0..ARROW.len() {
            let ((x1, y1), (x2, y2)) = (ARROW[i], ARROW[(i + 1) % ARROW.len()]);
            if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
                odd = !odd;
            }
        }
        odd
    };
    let color = |x: f32, y: f32| -> Option<[f32; 3]> {
        let d = |v: f32| ((v - 32.0).abs() - 18.0).max(0.0);
        if d(x).hypot(d(y)) > 14.0 {
            return None;
        }
        if inside(x, y) {
            return Some([255.0; 3]);
        }
        let r = (x - 38.0).hypot(y - 38.0);
        let a = if (r - 16.0).abs() < 1.5 { 0.5 } else if (r - 9.0).abs() < 1.5 { 0.8 } else { 0.0 };
        Some([43.0, 108.0, 176.0].map(|c| c + (255.0 - c) * a))
    };
    let mut out = vec![size, size];
    for i in 0..size * size {
        let (mut sum, mut n) = ([0.0; 3], 0.0);
        for s in 0..16 {
            let at = |p: u32, s: u32| (p as f32 + (s as f32 + 0.5) / 4.0) * 64.0 / size as f32;
            if let Some(c) = color(at(i % size, s % 4), at(i / size, s / 4)) {
                (0..3).for_each(|j| sum[j] += c[j]);
                n += 1.0;
            }
        }
        let c = |j: usize| if n > 0.0 { (sum[j] / n) as u32 } else { 0 };
        out.push(((n * 255.0 / 16.0) as u32) << 24 | c(0) << 16 | c(1) << 8 | c(2));
    }
    out
}
