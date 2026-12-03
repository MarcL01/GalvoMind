//! Draw a laser point stream the way it looks projected on a wall.
//!
//! Pure Rust, no GPU: the same code renders the editor preview in the
//! browser (WASM), the projector windows in the desktop emulator, and later
//! PNG previews for the MCP server. Light is accumulated additively (overlaps
//! get brighter, like real beams), then an optional glow pass softens it.
//!
//! TODO: beam persistence across frames, WebGL/wgpu path for large previews.

use laser_core::Point;

/// Rendering options.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Background colour (RGB).
    pub background: [u8; 3],
    /// Strength of the glow pass (0 = off).
    pub glow: f32,
    /// Draw blanked travel moves as faint grey lines (debug view).
    pub show_blanked: bool,
    /// Overall exposure multiplier.
    pub exposure: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            background: [4, 4, 8],
            glow: 0.6,
            show_blanked: false,
            exposure: 1.0,
        }
    }
}

/// Render `points` (played in order) into an RGBA8 buffer of `width * height * 4` bytes.
///
/// Normalised `-1..=1` coordinates map to the largest centred square.
#[must_use]
pub fn render_rgba(points: &[Point], width: u32, height: u32, style: &Style) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut acc = vec![[0.0f32; 3]; w * h];
    let side = width.min(height) as f32;
    let (ox, oy) = ((width as f32 - side) / 2.0, (height as f32 - side) / 2.0);
    let to_px = |p: &Point| {
        (
            ox + f32::midpoint(p.x.clamp(-1.0, 1.0), 1.0) * (side - 1.0),
            oy + (1.0 - f32::midpoint(p.y.clamp(-1.0, 1.0), 1.0)) * (side - 1.0),
        )
    };

    for seg in points.windows(2) {
        let (a, b) = (&seg[0], &seg[1]);
        let color = if b.is_blank() {
            if !style.show_blanked {
                continue;
            }
            [0.08, 0.08, 0.08]
        } else {
            [b.r, b.g, b.b]
        };
        let ((x0, y0), (x1, y1)) = (to_px(a), to_px(b));
        let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil().max(1.0) as usize;
        // Each segment deposits the same total light regardless of length, so
        // slow (dense) parts of the path glow brighter, like real galvos.
        let per = 0.9 / steps as f32 * (steps as f32).sqrt().min(6.0);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            let (xi, yi) = (x.round() as isize, y.round() as isize);
            if xi >= 0 && yi >= 0 && (xi as usize) < w && (yi as usize) < h {
                let px = &mut acc[yi as usize * w + xi as usize];
                for c in 0..3 {
                    px[c] += color[c] * per;
                }
            }
        }
    }

    if style.glow > 0.0 {
        let blurred = box_blur(&box_blur(&acc, w, h, 3), w, h, 3);
        for (px, g) in acc.iter_mut().zip(&blurred) {
            for c in 0..3 {
                px[c] += g[c] * style.glow * 3.0;
            }
        }
    }

    let mut out = Vec::with_capacity(w * h * 4);
    for px in &acc {
        for c in 0..3 {
            let v = 1.0 - (-px[c] * style.exposure * 2.5).exp(); // soft tone map
            out.push(style.background[c].saturating_add((v * 255.0) as u8));
        }
        out.push(255);
    }
    out
}

/// Separable box blur with radius `r`.
fn box_blur(src: &[[f32; 3]], w: usize, h: usize, r: usize) -> Vec<[f32; 3]> {
    let norm = 1.0 / (2 * r + 1) as f32;
    let mut tmp = vec![[0.0f32; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = [0.0f32; 3];
            for k in x.saturating_sub(r)..=(x + r).min(w - 1) {
                let p = src[y * w + k];
                (0..3).for_each(|c| s[c] += p[c]);
            }
            tmp[y * w + x] = s.map(|v| v * norm);
        }
    }
    let mut out = vec![[0.0f32; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = [0.0f32; 3];
            for k in y.saturating_sub(r)..=(y + r).min(h - 1) {
                let p = tmp[k * w + x];
                (0..3).for_each(|c| s[c] += p[c]);
            }
            out[y * w + x] = s.map(|v| v * norm);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit_pixels(buf: &[u8], bg: [u8; 3]) -> usize {
        buf.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > bg[0] + 20 || p[1] > bg[1] + 20 || p[2] > bg[2] + 20)
            .count()
    }

    #[test]
    fn draws_lit_segments_only() {
        let style = Style {
            glow: 0.0,
            ..Style::default()
        };
        let lit = [
            Point::new(-0.5, 0.0, 0.0, 1.0, 0.0),
            Point::new(0.5, 0.0, 0.0, 1.0, 0.0),
        ];
        let buf = render_rgba(&lit, 64, 64, &style);
        assert_eq!(buf.len(), 64 * 64 * 4);
        assert!(lit_pixels(&buf, style.background) > 20);
        // Green only.
        assert!(
            buf.as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] <= style.background[0] + 1)
        );

        let blank = [Point::blank(-0.5, 0.0), Point::blank(0.5, 0.0)];
        assert_eq!(
            lit_pixels(&render_rgba(&blank, 64, 64, &style), style.background),
            0
        );
    }

    #[test]
    fn non_square_output_is_centred() {
        let pts = [
            Point::new(0.0, -1.0, 1.0, 1.0, 1.0),
            Point::new(0.0, 1.0, 1.0, 1.0, 1.0),
        ];
        let buf = render_rgba(
            &pts,
            100,
            50,
            &Style {
                glow: 0.0,
                ..Style::default()
            },
        );
        // A vertical line at x = 0 lands in the middle column.
        let mid = (10 * 100 + 50) * 4;
        let bg = Style::default().background[0];
        assert!(buf[mid] > bg + 20 || buf[mid - 4] > bg + 20);
        // Nothing drawn outside the centred square.
        assert!(buf[(10 * 100 + 5) * 4] <= bg + 1);
    }
}
