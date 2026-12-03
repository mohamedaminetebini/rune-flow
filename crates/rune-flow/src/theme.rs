//! The flow's colours.

use rune::Color;
use rune::tok;

/// Colours for everything the canvas draws. Start from [`Theme::dark`] or [`Theme::light`]
/// and change any field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Behind everything. A [`Background::fill`](crate::Background::fill) overrides it.
    pub canvas: Color,
    /// The background pattern. A [`Background::color`](crate::Background::color) overrides it.
    pub pattern: Color,
    /// Node boxes. Keep it opaque, or the pattern shows through.
    pub node: Color,
    /// The outline of a node and of an edge's label.
    pub node_border: Color,
    /// Node labels.
    pub text: Color,
    /// Keep it opaque: a translucent curve looks beaded where its segments overlap.
    pub edge: Color,
    /// The dots, and the ring around them.
    pub handle: Color,
    /// The outline of a dot.
    pub handle_ring: Color,
    /// The outline of a selected node, and a selected edge.
    pub selected: Color,
    /// Node corner radius, in flow points.
    pub node_radius: f32,
    /// The width of a node's outline in points. A selected node's is at least 2.
    pub node_border_width: f32,
    /// A hard shadow under each node, `shadow_offset` away. Transparent for none.
    pub shadow: Color,
    /// How far right and down the shadow sits.
    pub shadow_offset: [f32; 2],
    /// A band around a selected node. Transparent for none.
    pub halo: Color,
    /// The width of an edge's line in points.
    pub edge_width: f32,
}

/// How far the halo reaches past a selected node.
pub(crate) const HALO: f32 = 8.0;

impl Theme {
    /// Rune's dark colours.
    pub fn dark() -> Self {
        let t = tok::theme(true);
        Theme {
            canvas: t.bg,
            pattern: Color::WHITE.alpha(0.12),
            node: t.bg.mix(Color::WHITE, 0.02),
            node_border: Color::WHITE.alpha(0.16),
            text: t.text,
            edge: t.bg.mix(Color::WHITE, 0.18),
            handle: t.bg.mix(Color::WHITE, 0.6),
            handle_ring: t.bg,
            selected: tok::accent(0, true),
            node_radius: 8.0,
            node_border_width: 1.0,
            shadow: Color::TRANSPARENT,
            shadow_offset: [0.0, 0.0],
            halo: Color::TRANSPARENT,
            edge_width: 1.5,
        }
    }

    /// Rune's light colours.
    pub fn light() -> Self {
        let t = tok::theme(false);
        Theme {
            canvas: t.bg,
            pattern: Color::BLACK.alpha(0.18),
            node: Color::WHITE,
            node_border: Color::BLACK.alpha(0.16),
            text: t.text,
            edge: t.bg.mix(Color::BLACK, 0.5),
            handle: t.bg.mix(Color::BLACK, 0.75),
            handle_ring: Color::WHITE,
            selected: tok::accent(0, false),
            node_radius: 8.0,
            node_border_width: 1.0,
            shadow: Color::TRANSPARENT,
            shadow_offset: [0.0, 0.0],
            halo: Color::TRANSPARENT,
            edge_width: 1.5,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::dark()
    }
}
