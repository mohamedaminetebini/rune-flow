//! Nodes: the boxes on the flow canvas, and the changes the canvas reports about them.

use std::rc::Rc;

use rune::tok::type_;
use rune::{Anim, Color, Cursor, Drag, El, Phase, Shadow, Spring, el, row, spacer, text};

use crate::theme::HALO;
use crate::{
    CLICK_SLOP, Connection, FlowChange, OnChange, Port, PortKind, Selection, Side, Theme, Viewport,
};

/// Diameter of a handle, in flow points.
const HANDLE: f32 = 9.0;
/// Size of the area around a dot that starts a connection.
const GRIP: f32 = 20.0;

fn flat(x: f32, y: f32, spread: f32, color: Color) -> Shadow {
    Shadow { x, y, blur: 0.0, spread, color, inset: false }
}

/// Room for a port's label, in flow points; longer text is cut off.
const PORT_LABEL: [f32; 2] = [64.0, 16.0];

/// A connection being pulled from a node.
#[derive(Clone, Debug, PartialEq)]
pub struct Pull {
    /// The side it leaves from.
    pub side: Side,
    /// The output port it leaves from, if the node has ports.
    pub port: Option<String>,
    /// Where the pointer is, in flow coordinates.
    pub to: [f32; 2],
}

#[cfg(feature = "serde")]
fn default_size() -> [f32; 2] {
    SIZE
}

/// The size of a node unless you say otherwise.
const SIZE: [f32; 2] = [160.0, 44.0];

/// One box on the canvas.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Node {
    /// Unique among the canvas's nodes; Rune uses it to follow a node between frames.
    pub id: String,
    /// Top-left corner, in flow coordinates (see [`Viewport`]).
    pub position: [f32; 2],
    /// Width and height in points.
    #[cfg_attr(feature = "serde", serde(default = "default_size"))]
    pub size: [f32; 2],
    /// Shown in the node unless you draw your own content, and read out to assistive technology.
    #[cfg_attr(feature = "serde", serde(default))]
    pub label: String,
    /// Your own tag for what sort of node this is, to choose its content by.
    #[cfg_attr(feature = "serde", serde(default))]
    pub kind: String,
    /// Named places where edges attach. With none, edges attach to the middle of any side.
    #[cfg_attr(feature = "serde", serde(default))]
    pub ports: Vec<Port>,
    /// Whether the user has selected the node. Set by [`FlowChange::apply`].
    #[cfg_attr(feature = "serde", serde(skip))]
    pub selected: bool,
    /// Whether the user is holding the node. Set by [`NodeChange::apply`].
    #[cfg_attr(feature = "serde", serde(skip))]
    pub dragging: bool,
    /// Whether the pointer is over the node. Set by [`NodeChange::apply`].
    #[cfg_attr(feature = "serde", serde(skip))]
    pub hovered: bool,
    /// While the user pulls a connection from this node: where from, and where to.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub connecting: Option<Pull>,
}

/// Something the user did to a node. The canvas never edits your nodes; apply these yourself.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeChange {
    /// The node was dragged to a new position.
    Moved {
        /// The node.
        id: String,
        /// Its new top-left corner, in flow coordinates.
        position: [f32; 2],
    },
    /// The user pressed on the node (`true`) or let go of it (`false`).
    Dragging {
        /// The node.
        id: String,
        /// Whether it is being held.
        dragging: bool,
    },
    /// The pointer came over the node (`true`) or left it (`false`).
    Hovered {
        /// The node.
        id: String,
        /// Whether the pointer is over it.
        hovered: bool,
    },
    /// A connection is being pulled from the node, or (`None`) no longer is.
    Connecting {
        /// The node being pulled from.
        id: String,
        /// Where it is pulled from, and where the pointer is.
        pull: Option<Pull>,
    },
}

impl NodeChange {
    /// Applies the change to your nodes. A change for a node that is gone does nothing.
    pub fn apply(&self, nodes: &mut [Node]) {
        let (NodeChange::Moved { id, .. }
        | NodeChange::Dragging { id, .. }
        | NodeChange::Hovered { id, .. }
        | NodeChange::Connecting { id, .. }) = self;
        let Some(node) = nodes.iter_mut().find(|n| &n.id == id) else {
            return;
        };
        match self.clone() {
            NodeChange::Moved { position, .. } => node.position = position,
            NodeChange::Dragging { dragging, .. } => node.dragging = dragging,
            NodeChange::Hovered { hovered, .. } => node.hovered = hovered,
            NodeChange::Connecting { pull, .. } => node.connecting = pull,
        }
    }
}

impl Node {
    /// A node of the default size, 160 by 44.
    pub fn new(id: impl Into<String>, position: [f32; 2], label: impl Into<String>) -> Self {
        Node {
            id: id.into(),
            position,
            size: SIZE,
            label: label.into(),
            kind: String::new(),
            ports: Vec::new(),
            selected: false,
            dragging: false,
            hovered: false,
            connecting: None,
        }
    }

    /// Sets the width and height in points.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = [width, height];
        self
    }

    /// Sets your own tag for the node.
    pub fn kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = kind.into();
        self
    }

    /// Adds a port.
    pub fn port(mut self, port: Port) -> Self {
        self.ports.push(port);
        self
    }

    /// Where a port is, from the node's top-left, and the side it is on.
    fn place(&self, port: &Port) -> (Side, [f32; 2]) {
        let sharing = || self.ports.iter().filter(|p| p.side == port.side);
        let index = sharing().position(|p| p.id == port.id).unwrap_or(0);
        let along = (index + 1) as f32 / (sharing().count() + 1) as f32;
        let [width, height] = self.size;
        let [x, y] = port.side.anchor(self.size);
        let point = match port.side {
            Side::Top | Side::Bottom => [width * along, y],
            Side::Left | Side::Right => [x, height * along],
        };
        (port.side, point)
    }

    /// Where an edge attaches, in flow coordinates, and which way it leaves: the named port
    /// if the node has it, otherwise the middle of `side`.
    pub(crate) fn attach(&self, port: Option<&str>, side: Side) -> (Side, [f32; 2]) {
        let (side, [x, y]) = port
            .and_then(|id| self.ports.iter().find(|p| p.id == id))
            .map_or_else(|| (side, side.anchor(self.size)), |port| self.place(port));
        (side, [self.position[0] + x, self.position[1] + y])
    }

    pub(crate) fn to_el<S: 'static>(
        &self,
        viewport: Viewport,
        theme: Theme,
        content: Option<El>,
        handles: &[Side],
        nodes: Rc<[Node]>,
        on_change: OnChange<S>,
    ) -> El {
        let content =
            content.unwrap_or_else(|| text(self.label.clone()).font(type_::BODY).color(theme.text));
        let id = self.id.clone();
        let hover_id = self.id.clone();
        let (handle_change, hover_change) = (on_change.clone(), on_change.clone());
        let [x, y] = self.position;
        let [left, top] = viewport.to_screen(self.position);
        let [width, height] = self.size;
        let selected = self.selected;
        let others: Vec<(String, [f32; 2])> = nodes
            .iter()
            .filter(|n| selected && n.selected && n.id != self.id)
            .map(|n| (n.id.clone(), n.position))
            .collect();
        let [dx, dy] = theme.shadow_offset;
        let mut shell = el();
        if selected && theme.halo.a > 0.0 {
            shell = shell.box_shadow(flat(0.0, 0.0, HALO, theme.halo));
        }
        if theme.shadow.a > 0.0 {
            shell = shell.box_shadow(flat(dx, dy, 0.0, theme.shadow));
        }
        shell
            .key(format!("node-{}", self.id))
            .label(self.label.clone())
            .absolute(left, top)
            .size(width, height)
            .scale(viewport.zoom)
            .origin(0.0, 0.0)
            .scale_motion(Anim::INSTANT)
            .motion(Spring::NONE)
            .center()
            .radius(theme.node_radius)
            .fill(theme.node)
            .border(
                if self.selected {
                    theme.node_border_width.max(2.0)
                } else {
                    theme.node_border_width
                },
                if self.selected { theme.selected } else { theme.node_border },
            )
            .cursor(if self.dragging { Cursor::Grabbing } else { Cursor::Grab })
            .on_drag(move |state: &mut S, drag: &mut Drag, tx| {
                if drag.phase == Phase::Down && (tx.mods().shift || tx.mods().cmd) {
                    drag.data = 1.0;
                    on_change(state, FlowChange::Select(Selection::ToggleNode(id.clone())));
                }
                if drag.data == 1.0 {
                    return;
                }
                if drag.phase != Phase::Move {
                    let dragging = drag.phase == Phase::Down;
                    let change = NodeChange::Dragging { id: id.clone(), dragging };
                    on_change(state, FlowChange::Node(change));
                    let clicked = !dragging && drag.dx.hypot(drag.dy) < CLICK_SLOP;
                    if (dragging && !selected) || (clicked && !drag.cancelled()) {
                        on_change(state, FlowChange::Select(Selection::Node(id.clone())));
                    }
                    return;
                }
                let by = [drag.x - drag.start_x, drag.y - drag.start_y];
                if by != [0.0, 0.0] {
                    let moved = std::iter::once((&id, [x, y]));
                    for (id, [x, y]) in moved.chain(others.iter().map(|(id, p)| (id, *p))) {
                        let position = [x + by[0], y + by[1]];
                        let change = NodeChange::Moved { id: id.clone(), position };
                        on_change(state, FlowChange::Node(change));
                    }
                }
            })
            .child(content)
            .children(self.ports.iter().filter_map(|port| self.port_label(port, theme)))
            .children(handles.iter().map(|&side| {
                let at = side.anchor(self.size);
                let key = format!("handle-{side:?}-{}", self.id);
                self.handle(key, at, Some((side, None)), theme, &nodes, &handle_change)
            }))
            .children(self.ports.iter().map(|port| {
                let (side, at) = self.place(port);
                let key = format!("port-{}-{}", port.id, self.id);
                let pulls = (port.kind == PortKind::Output).then(|| (side, Some(port.id.clone())));
                self.handle(key, at, pulls, theme, &nodes, &handle_change)
            }))
            .on_hover_change(move |state: &mut S, hovered, _| {
                let id = hover_id.clone();
                let change = NodeChange::Hovered { id, hovered };
                hover_change(state, FlowChange::Node(change));
            })
    }

    /// A port's text, just inside the node.
    fn port_label(&self, port: &Port, theme: Theme) -> Option<El> {
        if port.label.is_empty() {
            return None;
        }
        let (side, [x, y]) = self.place(port);
        let [width, height] = PORT_LABEL;
        let inset = GRIP / 2.0;
        let [left, top] = match side {
            Side::Left => [x + inset, y - height / 2.0],
            Side::Right => [x - inset - width, y - height / 2.0],
            Side::Top => [x - width / 2.0, y + inset / 2.0],
            Side::Bottom => [x - width / 2.0, y - inset / 2.0 - height],
        };
        let name =
            text(port.label.clone()).font(type_::LABEL).color(theme.text.alpha(0.65)).truncate();
        let line = row().absolute(left, top).size(width, height).items_center();
        Some(match side {
            Side::Left => line.child(name),
            Side::Right => line.child(spacer()).child(name),
            Side::Top | Side::Bottom => line.center().child(name),
        })
    }

    /// A dot centred at `at`, from the node's top-left. With `pulls` (the side and port),
    /// dragging from it pulls a connection.
    fn handle<S: 'static>(
        &self,
        key: String,
        at: [f32; 2],
        pulls: Option<(Side, Option<String>)>,
        theme: Theme,
        nodes: &Rc<[Node]>,
        on_change: &OnChange<S>,
    ) -> El {
        let [left, top] = [at[0] - GRIP / 2.0, at[1] - GRIP / 2.0];
        let corner = [self.position[0] + left, self.position[1] + top];
        let dot = el()
            .size(HANDLE, HANDLE)
            .radius(HANDLE / 2.0)
            .fill(theme.handle)
            .border(1.0, theme.handle_ring);
        let grip = el().key(key).absolute(left, top).size(GRIP, GRIP).center().child(dot);
        let Some((side, port)) = pulls else {
            return grip;
        };
        let (id, nodes, on_change) = (self.id.clone(), nodes.clone(), on_change.clone());
        grip.cursor(Cursor::Crosshair).on_drag(move |state: &mut S, drag: &mut Drag, _| {
            let to = [corner[0] + drag.x, corner[1] + drag.y];
            let pull = (drag.phase != Phase::Up).then(|| Pull { side, port: port.clone(), to });
            let change = NodeChange::Connecting { id: id.clone(), pull };
            on_change(state, FlowChange::Node(change));
            if drag.phase == Phase::Up
                && !drag.cancelled()
                && let Some(connection) = Connection::at(&id, side, port.as_deref(), to, &nodes)
            {
                on_change(state, FlowChange::Connect(connection));
            }
        })
    }
}
