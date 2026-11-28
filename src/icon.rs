//! Programmatic window icon: a white "V" on a black rounded square.
//!
//! Generating the pixels keeps the repository free of binary icon assets while
//! still giving the executable a proper icon in the taskbar and Alt-Tab.

use eframe::egui::IconData;

const SIZE: usize = 64;

fn distance_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let length_sq = vx * vx + vy * vy;
    let t = if length_sq == 0.0 {
        0.0
    } else {
        ((wx * vx + wy * vy) / length_sq).clamp(0.0, 1.0)
    };
    let dx = px - (ax + t * vx);
    let dy = py - (ay + t * vy);
    (dx * dx + dy * dy).sqrt()
}

fn inside_rounded_square(x: f32, y: f32, radius: f32) -> bool {
    let cx = x.clamp(radius, 1.0 - radius);
    let cy = y.clamp(radius, 1.0 - radius);
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius
}

/// Build the 64×64 RGBA icon.
pub fn app_icon() -> IconData {
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let fx = (x as f32 + 0.5) / SIZE as f32;
            let fy = (y as f32 + 0.5) / SIZE as f32;
            let index = (y * SIZE + x) * 4;

            if !inside_rounded_square(fx, fy, 0.22) {
                continue; // transparent outside the squircle
            }

            let d = distance_to_segment(fx, fy, 0.28, 0.28, 0.5, 0.74)
                .min(distance_to_segment(fx, fy, 0.5, 0.74, 0.72, 0.28));
            let (r, g, b, a) = if d < 0.055 {
                (244, 244, 247, 255)
            } else if d < 0.085 {
                // Anti-aliased edge between the glyph and the background.
                let t = (d - 0.055) / 0.03;
                (
                    (244.0 * (1.0 - t) + 12.0 * t) as u8,
                    (244.0 * (1.0 - t) + 12.0 * t) as u8,
                    (247.0 * (1.0 - t) + 13.0 * t) as u8,
                    255,
                )
            } else {
                (12, 12, 13, 255)
            };
            rgba[index] = r;
            rgba[index + 1] = g;
            rgba[index + 2] = b;
            rgba[index + 3] = a;
        }
    }
    IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_the_expected_shape() {
        let icon = app_icon();
        assert_eq!(icon.rgba.len(), SIZE * SIZE * 4);
        assert_eq!(icon.width, SIZE as u32);
        // Corner is transparent, centre is opaque.
        assert_eq!(icon.rgba[3], 0);
        let centre = ((SIZE / 2) * SIZE + SIZE / 2) * 4;
        assert_eq!(icon.rgba[centre + 3], 255);
        // The glyph must actually be drawn somewhere.
        let bright = icon
            .rgba
            .chunks_exact(4)
            .filter(|p| p[0] > 200 && p[3] == 255)
            .count();
        assert!(bright > 40, "expected visible glyph pixels, got {bright}");
    }

    #[test]
    fn segment_distance_is_zero_on_the_line() {
        assert!(distance_to_segment(0.5, 0.5, 0.0, 0.5, 1.0, 0.5) < 1e-6);
        assert!(distance_to_segment(0.5, 0.6, 0.0, 0.5, 1.0, 0.5) > 0.09);
    }
}
