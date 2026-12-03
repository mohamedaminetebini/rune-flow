//! Selecting and deleting.

use crate::{Edge, Node};

/// How the user changed what is selected.
#[derive(Clone, Debug, PartialEq)]
pub enum Selection {
    /// Only this node.
    Node(String),
    /// Only this edge.
    Edge(String),
    /// Add this node to the selection, or take it out (Shift or Ctrl + click).
    ToggleNode(String),
    /// Add this edge to the selection, or take it out.
    ToggleEdge(String),
    /// Exactly these, from a selection box.
    Many {
        /// The ids of the nodes.
        nodes: Vec<String>,
        /// The ids of the edges.
        edges: Vec<String>,
    },
    /// Clear the selection.
    Nothing,
}

impl Selection {
    /// Updates the `selected` flags.
    pub fn apply(&self, nodes: &mut [Node], edges: &mut [Edge]) {
        for node in nodes {
            node.selected = match self {
                Selection::Node(id) => *id == node.id,
                Selection::ToggleNode(id) => node.selected != (*id == node.id),
                Selection::ToggleEdge(_) => node.selected,
                Selection::Many { nodes, .. } => nodes.contains(&node.id),
                Selection::Edge(_) | Selection::Nothing => false,
            };
        }
        for edge in edges {
            edge.selected = match self {
                Selection::Edge(id) => *id == edge.id,
                Selection::ToggleEdge(id) => edge.selected != (*id == edge.id),
                Selection::ToggleNode(_) => edge.selected,
                Selection::Many { edges, .. } => edges.contains(&edge.id),
                Selection::Node(_) | Selection::Nothing => false,
            };
        }
    }

    /// The nodes touching the flow rectangle from `min` to `max`, and the edges between them.
    pub(crate) fn within(min: [f32; 2], max: [f32; 2], nodes: &[Node], edges: &[Edge]) -> Self {
        let touches = |n: &&Node| {
            (0..2).all(|i| n.position[i] <= max[i] && n.position[i] + n.size[i] >= min[i])
        };
        let nodes: Vec<String> = nodes.iter().filter(touches).map(|n| n.id.clone()).collect();
        let edges = edges
            .iter()
            .filter(|e| nodes.contains(&e.source) && nodes.contains(&e.target))
            .map(|e| e.id.clone())
            .collect();
        Selection::Many { nodes, edges }
    }
}

/// What the user asked to remove.
#[derive(Clone, Debug, PartialEq)]
pub struct Deletion {
    /// The ids of the nodes to remove.
    pub nodes: Vec<String>,
    /// The ids of the edges to remove.
    pub edges: Vec<String>,
}

impl Deletion {
    /// The selected items, or `None` if nothing is selected.
    pub(crate) fn selected(nodes: &[Node], edges: &[Edge]) -> Option<Self> {
        let deletion = Deletion {
            nodes: nodes.iter().filter(|n| n.selected).map(|n| n.id.clone()).collect(),
            edges: edges.iter().filter(|e| e.selected).map(|e| e.id.clone()).collect(),
        };
        (!deletion.nodes.is_empty() || !deletion.edges.is_empty()).then_some(deletion)
    }

    /// Removes them, along with every edge that joined a removed node.
    pub fn apply(&self, nodes: &mut Vec<Node>, edges: &mut Vec<Edge>) {
        nodes.retain(|n| !self.nodes.contains(&n.id));
        edges.retain(|e| {
            !self.edges.contains(&e.id)
                && !self.nodes.contains(&e.source)
                && !self.nodes.contains(&e.target)
        });
    }
}
