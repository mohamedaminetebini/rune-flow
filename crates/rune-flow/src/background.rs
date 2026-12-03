//! Canvas backgrounds: presets you can adjust, or your own drawing.

use std::rc::Rc;

use rune::{Color, El, LineCap, Shape, canvas_with};

use crate::{Theme, Viewport};

/// The smallest spacing between pattern repeats, so a tiny gap cannot flood the GPU.
const MIN_GAP: f32 = 4.0;
/// Zoomed out past this spacing, repeats are skipped.
const SPARSE_GAP: f32 = 12.0;

#[derive(Clone)]
enum Pattern {
    Solid,
    Dots,
    Lines,
    Cross,
    Custom(Rc<dyn Fn([f32; 2], Viewport) -> Shape>),
}

/// What the flow canvas paints behind its nodes.
#[derive(Clone)]
pub struct Background {
    pattern: Pattern,
    /// `None` takes the theme's colour.
    fill: Option<Color>,
    color: Option<Color>,
    gap: f32,
    size: f32,
}

impl Background {
    fn preset(pattern: Pattern, size: f32) -> Self {
        Background { pattern, fill: None, color: None, gap: 24.0, size }
    }

    /// A flat colour with no pattern.
    pub fn solid() -> Self {
        Self::preset(Pattern::Solid, 0.0)
    }

    /// A grid of dots; `size` is the dot diameter.
    pub fn dots() -> Self {
        Self::preset(Pattern::Dots, 2.0)
    }

    /// Full grid lines; `size` is the line width.
    pub fn lines() -> Self {
        Self::preset(Pattern::Lines, 1.0)
    }

    /// Small crosses; `size` is the length of each arm pair.
    pub fn cross() -> Self {
        Self::preset(Pattern::Cross, 7.0)
    }

    /// Your own pattern: `draw` gets the canvas `[width, height]` in points, and the viewport
    /// to follow when panning and zooming.
    pub fn custom(draw: impl Fn([f32; 2], Viewport) -> Shape + 'static) -> Self {
        Self::preset(Pattern::Custom(Rc::new(draw)), 0.0)
    }

    /// The colour under the pattern.
    pub fn fill(mut self, fill: Color) -> Self {
        self.fill = Some(fill);
        self
    }

    /// The pattern's colour. Custom backgrounds choose their own.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Points between repeats, at least 4.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(MIN_GAP);
        self
    }

    /// Dot diameter, line width or cross length, depending on the preset.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size.max(0.0);
        self
    }

    fn shape(&self, [w, h]: [f32; 2], viewport: Viewport) -> Shape {
        let color = self.color.unwrap_or(Theme::dark().pattern);
        let size = self.size * viewport.zoom;
        let mut gap = self.gap * viewport.zoom;
        while gap < SPARSE_GAP.min(self.gap) {
            gap *= 2.0;
        }
        let [ox, oy] = viewport.offset;
        let mut shape = Shape::new();
        match &self.pattern {
            Pattern::Solid => {}
            Pattern::Custom(draw) => return draw([w, h], viewport),
            Pattern::Dots => {
                for x in steps(w, gap, ox) {
                    for y in steps(h, gap, oy) {
                        let rect = [x - size / 2.0, y - size / 2.0, size, size];
                        shape = shape.rounded_rect(rect, size / 2.0, color);
                    }
                }
            }
            Pattern::Lines => {
                for x in steps(w, gap, ox) {
                    shape = shape.line([x, 0.0], [x, h], size, LineCap::Butt, color);
                }
                for y in steps(h, gap, oy) {
                    shape = shape.line([0.0, y], [w, y], size, LineCap::Butt, color);
                }
            }
            Pattern::Cross => {
                let arm = size / 2.0;
                for x in steps(w, gap, ox) {
                    for y in steps(h, gap, oy) {
                        shape = shape
                            .line([x - arm, y], [x + arm, y], 1.0, LineCap::Butt, color)
                            .line([x, y - arm], [x, y + arm], 1.0, LineCap::Butt, color);
                    }
                }
            }
        }
        shape
    }

    pub(crate) fn into_el(mut self, viewport: Viewport, theme: &Theme) -> El {
        let fill = self.fill.unwrap_or(theme.canvas);
        self.color.get_or_insert(theme.pattern);
        canvas_with(move |size, _scale| self.shape(size, viewport)).w_full().h_full().fill(fill)
    }
}

impl Default for Background {
    fn default() -> Self {
        Self::dots()
    }
}

/// Pattern positions along one axis: half a gap past `offset`, and every gap from there.
fn steps(length: f32, gap: f32, offset: f32) -> impl Iterator<Item = f32> {
    let first = (offset + gap / 2.0).rem_euclid(gap);
    (0..).map(move |i| first + i as f32 * gap).take_while(move |&p| p < length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stay_inside_the_length() {
        assert_eq!(steps(50.0, 20.0, 0.0).collect::<Vec<_>>(), [10.0, 30.0]);
        assert_eq!(steps(50.0, 20.0, -15.0).collect::<Vec<_>>(), [15.0, 35.0]);
        assert_eq!(steps(0.0, 20.0, 0.0).count(), 0);
    }

    #[test]
    fn presets_draw_what_they_say() {
        let size = [48.0, 48.0];
        let v = Viewport::default();
        assert!(Background::solid().shape(size, v).is_empty());
        assert_eq!(Background::dots().shape(size, v).ops.len(), 4);
        assert_eq!(Background::lines().shape(size, v).ops.len(), 4);
        assert_eq!(Background::cross().shape(size, v).ops.len(), 8);
    }

    #[test]
    fn a_tiny_gap_is_clamped() {
        assert_eq!(Background::dots().gap(0.0).gap, MIN_GAP);
    }
}
