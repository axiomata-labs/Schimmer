//! Audio drawn: a recording's waveform and a level meter's recent history, painted by hand on a canvas.

use std::rc::Rc;

use gpui_kit::*;

/// The loudest part of each of `columns` equal stretches of `samples`, 0 to 1 — what a waveform draws.
pub fn peaks(samples: &[f32], columns: usize) -> Vec<f32> {
    if samples.is_empty() || columns == 0 {
        return Vec::new();
    }
    let per = samples.len().div_ceil(columns);
    samples
        .chunks(per)
        .map(|stretch| {
            stretch
                .iter()
                .fold(0.0_f32, |peak, s| peak.max(s.abs()))
                .min(1.0)
        })
        .collect()
}

/// A level in dBFS as a bar's height, 0 to 1: −60 dB and below is empty, 0 dB full.
pub fn level_height(dbfs: f32) -> f32 {
    ((dbfs + 60.0) / 60.0).clamp(0.0, 1.0)
}

/// A waveform of `peaks` in `colour`, mirrored around the middle.
pub fn waveform(peaks: Rc<[f32]>, colour: Hsla) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if peaks.is_empty() {
                return;
            }
            let width = bounds.size.width / peaks.len() as f32;
            let middle = bounds.size.height / 2.0;
            for (index, peak) in peaks.iter().enumerate() {
                // A hair of a line even in silence, so the length of the recording stays visible.
                let half = (middle * *peak).max(px(0.5));
                window.paint_quad(fill(
                    Bounds::new(
                        point(
                            bounds.origin.x + width * index as f32,
                            bounds.origin.y + middle - half,
                        ),
                        size((width - px(1.)).max(px(1.)), half * 2.0),
                    ),
                    colour,
                ));
            }
        },
    )
}

/// A level meter: the recent levels (dBFS, oldest first) as bars rising from the bottom, the newest on the right.
pub fn meter(levels: Rc<[f32]>, colour: Hsla) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if levels.is_empty() {
                return;
            }
            let width = bounds.size.width / levels.len() as f32;
            for (index, level) in levels.iter().enumerate() {
                let height = bounds.size.height * level_height(*level);
                window.paint_quad(fill(
                    Bounds::new(
                        point(
                            bounds.origin.x + width * index as f32,
                            bounds.bottom() - height,
                        ),
                        size((width - px(1.)).max(px(1.)), height),
                    ),
                    colour,
                ));
            }
        },
    )
}

#[cfg(test)]
mod tests {
    // Not `super::*`: that brings GPUI's own `test` attribute in over the standard one.
    use super::{level_height, peaks};

    #[test]
    fn peaks_cover_every_sample_in_the_columns_asked_for() {
        let samples: Vec<f32> = (0..1000)
            .map(|i| if i == 999 { -0.8 } else { 0.1 })
            .collect();
        let drawn = peaks(&samples, 10);
        assert_eq!(drawn.len(), 10);
        assert_eq!(drawn[9], 0.8, "the last sample is in the last column");
        assert!(peaks(&[], 10).is_empty());
        assert_eq!(peaks(&[2.0], 3), vec![1.0], "never above full");
    }

    #[test]
    fn a_level_is_a_height_between_silence_and_full_scale() {
        assert_eq!(level_height(-100.0), 0.0);
        assert_eq!(level_height(-30.0), 0.5);
        assert_eq!(level_height(3.0), 1.0);
    }
}
