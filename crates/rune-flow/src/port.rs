//! Ports: named places on a node where edges attach.

use crate::Side;

/// Which way connections go through a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PortKind {
    /// Connections arrive here: the node is the child.
    Input,
    /// Connections are pulled from here: the node is the parent.
    Output,
}

/// A named place on a node where edges attach. Give a node ports with [`Node::port`](crate::Node::port).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Port {
    /// Unique among its node's ports. Edges refer to the port by it.
    pub id: String,
    /// The side of the node the port sits on. Ports sharing a side are spaced evenly, in the
    /// order they were added.
    pub side: Side,
    /// Whether it takes connections or gives them.
    pub kind: PortKind,
    /// Shown inside the node next to the port; empty for none.
    #[cfg_attr(feature = "serde", serde(default))]
    pub label: String,
}

impl Port {
    /// An input on the left side.
    pub fn input(id: impl Into<String>) -> Self {
        Port { id: id.into(), side: Side::Left, kind: PortKind::Input, label: String::new() }
    }

    /// An output on the right side.
    pub fn output(id: impl Into<String>) -> Self {
        Port { id: id.into(), side: Side::Right, kind: PortKind::Output, label: String::new() }
    }

    /// Puts the port on another side.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Sets the text shown next to the port.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}
