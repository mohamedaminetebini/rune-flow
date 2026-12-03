//! Edges: curves from one node to another.

use rune::tok::type_;
use rune::{Anim, Color, Cursor, El, LineCap, Path, Shape, Spring, canvas_with, el, row, text};

use crate::{Curve, FlowChange, Node, OnChange, Selection, Theme, Viewport};

/// How far a curve leaves its node before turning, at least. Keeps edges readable when the
/// target is close to or left of the source.
const MIN_BEND: f32 = 40.0;

/// A side of a node, where an edge can attach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Side {
    /// The middle of the top edge.
    Top,
    /// The middle of the right side.
    Right,
    /// The middle of the bottom edge.
    Bottom,
    /// The middle of the left side.
    Left,
}

impl Side {
    pub(crate) const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    pub(crate) fn opposite(self) -> Side {
        match self {
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
        }
    }

    /// The middle of this side, from the node's top-left.
    pub(crate) fn anchor(self, [width, height]: [f32; 2]) -> [f32; 2] {
        match self {
            Side::Top => [width / 2.0, 0.0],
            Side::Right => [width, height / 2.0],
            Side::Bottom => [width / 2.0, height],
            Side::Left => [0.0, height / 2.0],
        }
    }

    /// `from`, moved outward from this side by half the distance to `to` along that
    /// direction, and at least [`MIN_BEND`].
    pub(crate) fn control(self, from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
        let bend = |axis: usize| ((to[axis] - from[axis]).abs() / 2.0).max(MIN_BEND);
        let [x, y] = from;
        match self {
            Side::Top => [x, y - bend(1)],
            Side::Right => [x + bend(0), y],
            Side::Bottom => [x, y + bend(1)],
            Side::Left => [x - bend(0), y],
        }
    }
}

#[cfg(feature = "serde")]
fn right() -> Side {
    Side::Right
}

#[cfg(feature = "serde")]
fn left() -> Side {
    Side::Left
}

#[cfg(feature = "serde")]
fn yes() -> bool {
    true
}

/// A connection from a parent node (`source`) to a child node (`target`). The parent shows a
/// dot where the edge leaves it.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Edge {
    /// Unique among the canvas's edges.
    pub id: String,
    /// The `id` of the parent node.
    pub source: String,
    /// The `id` of the child node.
    pub target: String,
    /// The parent's side the edge leaves from.
    #[cfg_attr(feature = "serde", serde(default = "right"))]
    pub source_side: Side,
    /// The child's side the edge arrives at.
    #[cfg_attr(feature = "serde", serde(default = "left"))]
    pub target_side: Side,
    /// The parent's output port; it overrides `source_side`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub source_port: Option<String>,
    /// The child's input port; it overrides `target_side`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub target_port: Option<String>,
    /// Text shown at the middle of the edge; empty for none.
    #[cfg_attr(feature = "serde", serde(default))]
    pub label: String,
    /// Whether an arrowhead points into the child.
    #[cfg_attr(feature = "serde", serde(default = "yes"))]
    pub arrow: bool,
    /// Whether the line is dashed, for a link that is not a step of the flow.
    #[cfg_attr(feature = "serde", serde(default))]
    pub dashed: bool,
    /// Whether the user has selected the edge. Set by [`FlowChange::apply`](crate::FlowChange).
    #[cfg_attr(feature = "serde", serde(skip))]
    pub selected: bool,
}

impl Edge {
    /// An edge with an arrowhead, from the parent's right side to the child's left.
    pub fn new(
        id: impl Into<String>,
        source: impl Into<String>,
        target: impl Into<String>,
    ) -> Self {
        Edge {
            id: id.into(),
            source: source.into(),
            target: target.into(),
            source_side: Side::Right,
            target_side: Side::Left,
            source_port: None,
            target_port: None,
            label: String::new(),
            arrow: true,
            dashed: false,
            selected: false,
        }
    }

    /// Sets the text shown at the middle of the edge.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Draws the line dashed.
    pub fn dashed(mut self, dashed: bool) -> Self {
        self.dashed = dashed;
        self
    }

    /// Edges have an arrowhead unless you pass `false`.
    pub fn arrow(mut self, arrow: bool) -> Self {
        self.arrow = arrow;
        self
    }

    /// Which sides the edge joins: the parent's, then the child's. Right to left by default.
    pub fn sides(mut self, source: Side, target: Side) -> Self {
        self.source_side = source;
        self.target_side = target;
        self
    }

    /// Joins an output port of the parent.
    pub fn source_port(mut self, port: impl Into<String>) -> Self {
        self.source_port = Some(port.into());
        self
    }

    /// Joins an input port of the child.
    pub fn target_port(mut self, port: impl Into<String>) -> Self {
        self.target_port = Some(port.into());
        self
    }

    /// The cubic Bézier `[start, control, control, end]`, or `None` if either node is gone.
    fn curve(&self, nodes: &[Node]) -> Option<[[f32; 2]; 4]> {
        let find = |id: &str| nodes.iter().find(|n| n.id == id);
        let (source, target) = (find(&self.source)?, find(&self.target)?);
        let (leaves, start) = source.attach(self.source_port.as_deref(), self.source_side);
        let (arrives, end) = target.attach(self.target_port.as_deref(), self.target_side);
        Some([start, leaves.control(start, end), arrives.control(end, start), end])
    }
}

/// A dash and the space after it, in flow points.
const DASH: [f32; 2] = [5.0, 6.0];

/// The curve cut into dashes of even length along it.
fn dashes([a, b, c, d]: [[f32; 2]; 4], zoom: f32) -> Vec<[[f32; 2]; 2]> {
    let point = |t: f32| {
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        [0, 1].map(|i| w[0] * a[i] + w[1] * b[i] + w[2] * c[i] + w[3] * d[i])
    };
    let [on, off] = DASH.map(|v| v * zoom);
    let mut out = Vec::new();
    let (mut from, mut travelled) = (a, 0.0);
    for step in 1..=200 {
        let to = point(step as f32 / 200.0);
        if travelled % (on + off) < on {
            out.push([from, to]);
        }
        travelled += (to[0] - from[0]).hypot(to[1] - from[1]);
        from = to;
    }
    out
}

/// An arrowhead's length and half its width, in flow points.
const ARROW: [f32; 2] = [9.0, 5.0];

/// The triangle with its tip at `tip`, pointing away from `from`.
fn arrowhead(from: [f32; 2], tip: [f32; 2], zoom: f32) -> [[f32; 2]; 3] {
    let [dx, dy] = [tip[0] - from[0], tip[1] - from[1]];
    let length = dx.hypot(dy).max(f32::EPSILON);
    let [ux, uy] = [dx / length, dy / length];
    let [back, half] = ARROW.map(|v| v * zoom);
    let base = [tip[0] - ux * back, tip[1] - uy * back];
    [tip, [base[0] - uy * half, base[1] + ux * half], [base[0] + uy * half, base[1] - ux * half]]
}

/// A label's room, in flow points; longer text is cut off.
const LABEL: [f32; 2] = [140.0, 22.0];

/// The labels, each centred on the middle of its edge. Clicking one selects its edge.
pub(crate) fn labels<S: 'static>(
    edges: &[Edge],
    nodes: &[Node],
    viewport: Viewport,
    theme: Theme,
    on_change: OnChange<S>,
) -> Vec<El> {
    let draw = |edge: &Edge| {
        let [a, b, c, d] = edge.curve(nodes)?;
        let middle = [0, 1].map(|i| (a[i] + 3.0 * b[i] + 3.0 * c[i] + d[i]) / 8.0);
        let [x, y] = viewport.to_screen(middle);
        let (id, change) = (edge.id.clone(), on_change.clone());
        let pill = el()
            .key(format!("label-{}", edge.id))
            .h(LABEL[1])
            .max_w(LABEL[0])
            .px(8.0)
            .center()
            .radius(6.0)
            .fill(theme.node)
            .border(1.0, if edge.selected { theme.selected } else { theme.node_border })
            .cursor(Cursor::Pointer)
            .on_press_tx(move |state: &mut S, tx| {
                let selection = if tx.mods().shift || tx.mods().cmd {
                    Selection::ToggleEdge(id.clone())
                } else {
                    Selection::Edge(id.clone())
                };
                change(state, FlowChange::Select(selection));
            })
            .child(text(edge.label.clone()).font(type_::BODY).color(theme.text).truncate());
        Some(
            row()
                .absolute(x - LABEL[0] / 2.0, y - LABEL[1] / 2.0)
                .size(LABEL[0], LABEL[1])
                .center()
                .scale(viewport.zoom)
                .scale_motion(Anim::INSTANT)
                .motion(Spring::NONE)
                .child(pill),
        )
    };
    edges.iter().filter(|e| !e.label.is_empty()).filter_map(draw).collect()
}

/// How near a click must be to an edge to select it, in canvas points.
const HIT: f32 = 6.0;

/// The id of the topmost edge drawn within reach of the canvas point `at`.
pub(crate) fn hit(edges: &[Curve], viewport: Viewport, at: [f32; 2]) -> Option<&str> {
    let near = |curve: &[[f32; 2]; 4]| {
        let [a, b, c, d] = curve.map(|point| viewport.to_screen(point));
        let point = |t: f32| {
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            [0, 1].map(|i| w[0] * a[i] + w[1] * b[i] + w[2] * c[i] + w[3] * d[i])
        };
        (0..48).any(|step| {
            let from = point(step as f32 / 48.0);
            let to = point((step + 1) as f32 / 48.0);
            distance_to_segment(at, from, to) <= HIT
        })
    };
    edges.iter().rev().find(|(_, c)| near(c)).map(|(id, _)| id.as_str())
}

fn distance_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Every drawn edge's id and curve, in flow coordinates.
pub(crate) fn curves(edges: &[Edge], nodes: &[Node]) -> Vec<Curve> {
    edges.iter().filter_map(|e| Some((e.id.clone(), e.curve(nodes)?))).collect()
}

/// The line following the pointer while the user pulls a connection from `node`.
fn pending(node: &Node) -> Option<[[f32; 2]; 4]> {
    let pull = node.connecting.as_ref()?;
    let (side, start) = node.attach(pull.port.as_deref(), pull.side);
    let end = pull.to;
    Some([start, side.control(start, end), side.opposite().control(end, start), end])
}

/// One layer holding every edge, to sit between the background and the nodes.
pub(crate) fn layer(
    edges: &[Edge],
    nodes: &[Node],
    viewport: Viewport,
    [color, selected]: [Color; 2],
    thickness: f32,
) -> El {
    let on_screen = |curve: [[f32; 2]; 4]| curve.map(|point| viewport.to_screen(point));
    let mut curves: Vec<_> = edges
        .iter()
        .filter_map(|e| Some((on_screen(e.curve(nodes)?), e.selected, e.arrow, e.dashed)))
        .chain(nodes.iter().filter_map(pending).map(|c| (on_screen(c), false, true, false)))
        .collect();
    curves.sort_by_key(|&(_, is_selected, _, _)| is_selected);
    canvas_with(move |_, _| {
        curves.iter().fold(Shape::new(), |shape, &(curve, is_selected, arrow, dashed)| {
            let [start, c1, c2, end] = curve;
            let (width, color) =
                if is_selected { (thickness + 1.0, selected) } else { (thickness, color) };
            let width = width * viewport.zoom;
            let shape = if dashed {
                dashes(curve, viewport.zoom)
                    .into_iter()
                    .fold(shape, |s, [a, b]| s.line(a, b, width, LineCap::Round, color))
            } else if (0..2).any(|i| [c1, c2, end].iter().all(|p| p[i] == start[i])) {
                shape.line(start, end, width, LineCap::Round, color)
            } else {
                let path = Path::new().move_to(start).cubic_to(c1, c2, end);
                shape.stroke_path(&path, width, LineCap::Round, color)
            };
            if arrow {
                shape.fill(arrowhead(c2, end, viewport.zoom).to_vec(), color)
            } else {
                shape
            }
        })
    })
    .absolute(0.0, 0.0)
    .w_full()
    .h_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes() -> Vec<Node> {
        vec![
            Node::new("a", [0.0, 0.0], "A").size(100.0, 40.0),
            Node::new("b", [300.0, 100.0], "B").size(100.0, 60.0),
        ]
    }

    #[test]
    fn an_edge_runs_from_the_right_side_to_the_left_side() {
        let curve = Edge::new("e", "a", "b").curve(&nodes());
        assert_eq!(curve, Some([[100.0, 20.0], [200.0, 20.0], [200.0, 130.0], [300.0, 130.0]]));
    }

    #[test]
    fn an_arrowhead_points_along_the_end_of_the_curve() {
        let head = arrowhead([0.0, 50.0], [100.0, 50.0], 1.0);
        assert_eq!(head, [[100.0, 50.0], [91.0, 55.0], [91.0, 45.0]]);
        let head = arrowhead([10.0, 0.0], [10.0, 40.0], 2.0);
        assert_eq!(head, [[10.0, 40.0], [0.0, 22.0], [20.0, 22.0]]);
    }

    #[test]
    fn an_edge_can_join_any_sides() {
        let edge = Edge::new("e", "a", "b").sides(Side::Bottom, Side::Top);
        assert_eq!(
            edge.curve(&nodes()),
            Some([[50.0, 40.0], [50.0, 80.0], [350.0, 60.0], [350.0, 100.0]])
        );
    }

    #[test]
    fn a_backward_edge_still_leaves_rightward() {
        let [start, c1, c2, end] = Edge::new("e", "b", "a").curve(&nodes()).unwrap();
        assert!(c1[0] > start[0] && c2[0] < end[0]);
    }

    #[test]
    fn an_edge_to_a_missing_node_is_skipped() {
        assert_eq!(Edge::new("e", "a", "gone").curve(&nodes()), None);
    }
}
