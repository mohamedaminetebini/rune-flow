//! Nodes: the boxes on the flow canvas, and the changes the canvas reports about them.

use std::rc::Rc;

use rune::tok::type_;
use rune::{Anim, Color, Cursor, Drag, El, Phase, Shadow, Spring, el, text};

use crate::theme::HALO;
use crate::{CLICK_SLOP, Connection, FlowChange, OnChange, Selection, Side, Theme, Viewport};

/// Diameter of a handle, in flow points.
const HANDLE: f32 = 9.0;
/// Size of the area around a dot that starts a connection.
const GRIP: f32 = 20.0;

fn flat(x: f32, y: f32, spread: f32, color: Color) -> Shadow {
    Shadow { x, y, blur: 0.0, spread, color, inset: false }
}

/// One box on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Unique among the canvas's nodes; Rune uses it to follow a node between frames.
    pub id: String,
    /// Top-left corner, in flow coordinates (see [`Viewport`]).
    pub position: [f32; 2],
    /// Width and height in points.
    pub size: [f32; 2],
    /// Shown in the node unless you draw your own content, and read out to assistive technology.
    pub label: String,
    /// Your own tag for what sort of node this is, to choose its content by.
    pub kind: String,
    /// Whether the user has selected the node. Set by [`FlowChange::apply`].
    pub selected: bool,
    /// Whether the user is holding the node. Set by [`NodeChange::apply`].
    pub dragging: bool,
    /// Whether the pointer is over the node. Set by [`NodeChange::apply`].
    pub hovered: bool,
    /// While the user pulls a connection from this node: the side, and where the pointer is.
    pub connecting: Option<(Side, [f32; 2])>,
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
        /// The side, and where the pointer is in flow coordinates.
        from: Option<(Side, [f32; 2])>,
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
        match *self {
            NodeChange::Moved { position, .. } => node.position = position,
            NodeChange::Dragging { dragging, .. } => node.dragging = dragging,
            NodeChange::Hovered { hovered, .. } => node.hovered = hovered,
            NodeChange::Connecting { from, .. } => node.connecting = from,
        }
    }
}

impl Node {
    /// A node of the default size, 160 by 44.
    pub fn new(id: impl Into<String>, position: [f32; 2], label: impl Into<String>) -> Self {
        Node {
            id: id.into(),
            position,
            size: [160.0, 44.0],
            label: label.into(),
            kind: String::new(),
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
        // The rest of the selection, which moves along with this node.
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
            // Zoom lands at once, in step with the position, edges and background.
            .scale_motion(Anim::INSTANT)
            // So does a move: easing there would leave the painted edges behind.
            .motion(Spring::NONE)
            .center()
            .radius(theme.node_radius)
            // Opaque, so the background pattern does not show through.
            .fill(theme.node)
            .border(
                if self.selected {
                    theme.node_border_width.max(2.0)
                } else {
                    theme.node_border_width
                },
                if self.selected { theme.selected } else { theme.node_border },
            )
            // An open hand over the node, a closed one while holding it.
            .cursor(if self.dragging { Cursor::Grabbing } else { Cursor::Grab })
            .on_drag(move |state: &mut S, drag: &mut Drag, tx| {
                // `data` remembers a Shift or Ctrl press, which only toggles the selection.
                if drag.phase == Phase::Down && (tx.mods().shift || tx.mods().cmd) {
                    drag.data = 1.0;
                    on_change(state, FlowChange::Select(Selection::ToggleNode(id.clone())));
                }
                if drag.data == 1.0 {
                    return;
                }
                if drag.phase != Phase::Move {
                    // `Up` also arrives when the gesture is cancelled.
                    let dragging = drag.phase == Phase::Down;
                    let change = NodeChange::Dragging { id: id.clone(), dragging };
                    on_change(state, FlowChange::Node(change));
                    // Pressing a selected node keeps the group, so it can be dragged; a
                    // click that goes nowhere narrows the selection to this node.
                    let clicked = !dragging && drag.dx.hypot(drag.dy) < CLICK_SLOP;
                    if (dragging && !selected) || (clicked && !drag.cancelled()) {
                        on_change(state, FlowChange::Select(Selection::Node(id.clone())));
                    }
                    return;
                }
                // The pointer is measured from the node as drawn, so this keeps the
                // grabbed point under the pointer.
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
            // A dot on each side where children are plugged in; the rest only on request.
            .children(
                handles
                    .iter()
                    .map(|&side| self.handle(side, theme, nodes.clone(), handle_change.clone())),
            )
            .on_hover_change(move |state: &mut S, hovered, _| {
                let id = hover_id.clone();
                let change = NodeChange::Hovered { id, hovered };
                hover_change(state, FlowChange::Node(change));
            })
    }

    /// A dot centred on the middle of one side. Dragging from it pulls a connection.
    fn handle<S: 'static>(
        &self,
        side: Side,
        theme: Theme,
        nodes: Rc<[Node]>,
        on_change: OnChange<S>,
    ) -> El {
        let id = self.id.clone();
        let [x, y] = side.anchor(self.size);
        let [left, top] = [x - GRIP / 2.0, y - GRIP / 2.0];
        let corner = [self.position[0] + left, self.position[1] + top];
        let dot = el()
            .size(HANDLE, HANDLE)
            .radius(HANDLE / 2.0)
            .fill(theme.handle)
            .border(1.0, theme.handle_ring);
        el().key(format!("handle-{side:?}-{}", self.id))
            .absolute(left, top)
            .size(GRIP, GRIP)
            .center()
            .cursor(Cursor::Crosshair)
            .on_drag(move |state: &mut S, drag: &mut Drag, _| {
                let at = [corner[0] + drag.x, corner[1] + drag.y];
                let from = (drag.phase != Phase::Up).then_some((side, at));
                let change = NodeChange::Connecting { id: id.clone(), from };
                on_change(state, FlowChange::Node(change));
                if drag.phase == Phase::Up
                    && !drag.cancelled()
                    && let Some(connection) = Connection::at(&id, side, at, &nodes)
                {
                    on_change(state, FlowChange::Connect(connection));
                }
            })
            .child(dot)
    }
}
