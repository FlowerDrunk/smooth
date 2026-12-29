//! Colours for the space reserved by an always-visible bar. Each stop sees
//! just a short run of samples, so snapped windows can have different colours.
use crate::color::{rgb, Color};

pub const STOPS: usize = 9;
const GROUP: usize = 11;
pub const SAMPLES: usize = STOPS * GROUP;
pub type Tones = [Color; STOPS];

/// Keep the window's hue without carrying bright status colours or a
/// completely black/white edge all the way across the glass.
fn material(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    let light = ((l - 0.25) / 0.50).clamp(0.0, 1.0);
    let neutral = rgb(0x252a34).mix(rgb(0xe4eaf3), light);
    neutral.mix(Color::from_hsl(h, s.min(0.25), l.clamp(0.105, 0.99)), 0.54)
}

pub fn tones(bgra: &[u8]) -> Option<Tones> {
    let row: &[[u8; 4]; SAMPLES] = bgra.as_chunks::<4>().0.try_into().ok()?;
    // Median rather than average: a label, caret or progress indicator
    // should not change the background.
    let colors: Tones = std::array::from_fn(|i| {
        let median = |c: usize| {
            let mut values: [u8; GROUP] = std::array::from_fn(|j| row[i * GROUP + j][c]);
            values.sort_unstable();
            values[GROUP / 2] as f32 / 255.0
        };
        material(Color { r: median(2), g: median(1), b: median(0), a: 1.0 })
    });
    // Ignore a single contrasting patch between similar neighbours.
    Some(std::array::from_fn(|i| {
        if i > 0 && i + 1 < STOPS && distance(colors[i - 1], colors[i + 1]) < 0.08 && distance(colors[i], colors[i - 1]) > 0.20 {
            colors[i - 1].mix(colors[i + 1], 0.5)
        } else {
            colors[i]
        }
    }))
}

pub fn distance(a: Color, b: Color) -> f32 {
    (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs()).max((a.a - b.a).abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bright_and_dark_apps_get_soft_distinct_backgrounds() {
        let dark = tones(&[0; SAMPLES * 4]).unwrap()[0];
        let light = tones(&[255; SAMPLES * 4]).unwrap()[0];
        assert!(dark.r > 0.10 && dark.b < 0.22);
        assert!(light.r > 0.91 && light.b < 1.0);
        assert!(dark.contrast(light) > 9.0);
    }

    #[test]
    fn a_label_and_a_button_do_not_colour_the_bar() {
        let white = [255; SAMPLES * 4];
        let mut noisy = white;
        noisy[..4 * 4].fill(0);
        noisy[3 * GROUP * 4..4 * GROUP * 4].fill(0);
        assert_eq!(tones(&noisy), tones(&white));
    }

    #[test]
    fn snapped_windows_keep_both_colours_and_bgra_order() {
        let mut row = [255; SAMPLES * 4];
        for pixel in row[..SAMPLES / 2 * 4].chunks_exact_mut(4) {
            pixel.copy_from_slice(&[110, 50, 20, 0]);
        }
        let stops = tones(&row).unwrap();
        assert!(stops[0].b > stops[0].r);
        assert!(stops[0].contrast(stops[STOPS - 1]) > 6.0);
        assert!(tones(&row[..4]).is_none());
    }
}
