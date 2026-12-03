//! A small overview of the whole flow in the canvas's bottom-right corner.

use rune::{Cursor, Drag, El, Phase, Shape, canvas};

use crate::{FlowChange, Node, OnChange, Theme, Viewport, ViewportChange};

const SIZE: [f32; 2] = [180.0, 120.0];
const MARGIN: f32 = 12.0;
const PADDING: f32 = 10.0;

/// How flow points map into the minimap: `map = offset + scale * flow`.
#[derive(Clone, Copy)]
struct Map {
    scale: f32,
    offset: [f32; 2],
}

impl Map {
    /// Centred on the nodes and scaled by zoom, not by where the view is, so the map holds
    /// still while it is dragged.
    fn new(nodes: &[Node], viewport: Viewport) -> Option<Self> {
        let ViewportChange::Fit { min, max } = Viewport::fit(nodes)? else {
            return None;
        };
        let room = |i: usize| (SIZE[i] - 2.0 * PADDING) / (max[i] - min[i]).max(1.0);
        // Small enough that the rectangle for the view fits inside the map too.
        let view = |i: usize| 0.7 * SIZE[i] / (viewport.size[i] / viewport.zoom).max(1.0);
        let scale = room(0).min(room(1)).min(view(0)).min(view(1));
        let offset = [0, 1].map(|i| SIZE[i] / 2.0 - (min[i] + max[i]) / 2.0 * scale);
        Some(Map { scale, offset })
    }

    fn to_map(self, p: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| self.offset[i] + self.scale * p[i])
    }

    fn to_flow(self, p: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|i| (p[i] - self.offset[i]) / self.scale)
    }
}

pub(crate) fn minimap<S: 'static>(
    nodes: &[Node],
    viewport: Viewport,
    theme: Theme,
    on_change: OnChange<S>,
) -> Option<El> {
    let map = Map::new(nodes, viewport)?;
    let rect = |min: [f32; 2], max: [f32; 2]| {
        let (a, b) = (map.to_map(min), map.to_map(max));
        // Kept inside the map, whatever is off its edge.
        let a = [0, 1].map(|i| a[i].clamp(0.0, SIZE[i]));
        let b = [0, 1].map(|i| b[i].clamp(0.0, SIZE[i]));
        [a[0], a[1], b[0] - a[0], b[1] - a[1]]
    };
    let mut shape = nodes.iter().fold(Shape::new(), |shape, n| {
        let max = [n.position[0] + n.size[0], n.position[1] + n.size[1]];
        let color = if n.selected { theme.selected } else { theme.edge };
        shape.rounded_rect(rect(n.position, max), 1.5, color)
    });
    // The part of the flow on screen.
    let corner = |p: [f32; 2]| [0, 1].map(|i| (p[i] - viewport.offset[i]) / viewport.zoom);
    let [x, y, w, h] = rect(corner([0.0, 0.0]), corner(viewport.size));
    shape = shape.stroke_with(
        vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
        true,
        1.0,
        rune::LineCap::Butt,
        theme.selected,
    );
    Some(
        canvas(shape)
            .key("flow-minimap")
            .label("Minimap")
            .absolute(viewport.size[0] - MARGIN - SIZE[0], viewport.size[1] - MARGIN - SIZE[1])
            .size(SIZE[0], SIZE[1])
            .radius(6.0)
            .fill(theme.node)
            .border(1.0, theme.node_border)
            .cursor(Cursor::Pointer)
            .on_drag(move |state: &mut S, drag: &mut Drag, _| {
                if drag.phase != Phase::Up {
                    let at = map.to_flow([drag.x, drag.y]);
                    let change = ViewportChange::CenterOn { at };
                    on_change(state, FlowChange::Viewport(change));
                }
            }),
    )
}
