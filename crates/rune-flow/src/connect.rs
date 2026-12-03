//! Plugging a child into a parent by dragging from one of the parent's dots.

use crate::{Edge, Node, Side};

/// How far outside a node a release still counts as on it, in flow points.
const REACH: f32 = 10.0;

/// A connection the user made: from a side of the parent to a side of the child.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    /// The `id` of the parent node.
    pub source: String,
    /// The parent's side the connection was pulled from.
    pub source_side: Side,
    /// The `id` of the child node.
    pub target: String,
    /// The child's side nearest where it was released.
    pub target_side: Side,
}

impl Connection {
    /// What releasing at flow point `at` connects, if anything: the topmost other node there,
    /// on its side nearest that point.
    pub(crate) fn at(
        source: &str,
        source_side: Side,
        at: [f32; 2],
        nodes: &[Node],
    ) -> Option<Self> {
        let inside = |n: &&Node| {
            (0..2).all(|i| {
                at[i] >= n.position[i] - REACH && at[i] <= n.position[i] + n.size[i] + REACH
            })
        };
        // Later nodes draw on top.
        let target = nodes.iter().rev().find(inside)?;
        if target.id == source {
            return None;
        }
        let distance = |side: Side| {
            let [x, y] = side.anchor(target.size);
            (target.position[0] + x - at[0]).hypot(target.position[1] + y - at[1])
        };
        let target_side =
            Side::ALL.into_iter().min_by(|&a, &b| distance(a).total_cmp(&distance(b)))?;
        Some(Connection {
            source: source.to_owned(),
            source_side,
            target: target.id.clone(),
            target_side,
        })
    }

    /// Adds this connection as an edge. A child already plugged into this parent is moved to
    /// the new sides instead of being connected twice.
    pub fn apply(&self, edges: &mut Vec<Edge>) {
        let same = |e: &&mut Edge| e.source == self.source && e.target == self.target;
        if let Some(edge) = edges.iter_mut().find(same) {
            edge.source_side = self.source_side;
            edge.target_side = self.target_side;
            return;
        }
        let base = format!("{}-{}", self.source, self.target);
        let mut id = base.clone();
        let mut n = 2;
        while edges.iter().any(|e| e.id == id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        let edge = Edge::new(id, &self.source, &self.target);
        edges.push(edge.sides(self.source_side, self.target_side));
    }
}
