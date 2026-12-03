//! Plugging a child into a parent by dragging from one of the parent's dots.

use crate::{Edge, Node, PortKind, Side};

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
    /// The output port it was pulled from, if the parent has ports.
    pub source_port: Option<String>,
    /// The input port it was released nearest, if the child has ports.
    pub target_port: Option<String>,
}

impl Connection {
    /// What releasing at flow point `at` connects, if anything: the topmost other node there,
    /// on its input port nearest that point, or without ports its side nearest it. A node
    /// that has ports but no input takes nothing.
    pub(crate) fn at(
        source: &str,
        source_side: Side,
        source_port: Option<&str>,
        at: [f32; 2],
        nodes: &[Node],
    ) -> Option<Self> {
        let inside = |n: &&Node| {
            (0..2).all(|i| {
                at[i] >= n.position[i] - REACH && at[i] <= n.position[i] + n.size[i] + REACH
            })
        };
        let target = nodes.iter().rev().find(inside)?;
        if target.id == source {
            return None;
        }
        let distance = |port: Option<&str>, side: Side| {
            let (_, [x, y]) = target.attach(port, side);
            (x - at[0]).hypot(y - at[1])
        };
        let (target_side, target_port) = if target.ports.is_empty() {
            let side = Side::ALL
                .into_iter()
                .min_by(|&a, &b| distance(None, a).total_cmp(&distance(None, b)))?;
            (side, None)
        } else {
            let port =
                target.ports.iter().filter(|p| p.kind == PortKind::Input).min_by(|a, b| {
                    distance(Some(&a.id), a.side).total_cmp(&distance(Some(&b.id), b.side))
                })?;
            (port.side, Some(port.id.clone()))
        };
        Some(Connection {
            source: source.to_owned(),
            source_side,
            target: target.id.clone(),
            target_side,
            source_port: source_port.map(str::to_owned),
            target_port,
        })
    }

    /// Adds this connection as an edge. A child already plugged into this parent through the
    /// same ports is moved to the new sides instead of being connected twice.
    pub fn apply(&self, edges: &mut Vec<Edge>) {
        let same = |e: &&mut Edge| {
            e.source == self.source
                && e.target == self.target
                && e.source_port == self.source_port
                && e.target_port == self.target_port
        };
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
        let mut edge = edge.sides(self.source_side, self.target_side);
        edge.source_port = self.source_port.clone();
        edge.target_port = self.target_port.clone();
        edges.push(edge);
    }
}
