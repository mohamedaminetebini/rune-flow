#![doc = include_str!("../../../README.md")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod background;
mod connect;
mod controls;
mod edge;
mod minimap;
mod node;
mod port;
mod rules;
mod selection;
mod theme;
mod viewport;

use std::rc::Rc;

pub use background::Background;
pub use connect::Connection;
pub use edge::{Edge, Side};
pub use node::{Node, NodeChange, Pull};
pub use port::{Port, PortKind};
pub use rules::Rules;
use rune::{Cursor, Drag, El, Key, Phase, col, el};
pub use selection::{Deletion, Selection};
pub use theme::Theme;

/// A press on the empty canvas that moves less than this is a click, not a pan.
const CLICK_SLOP: f32 = 4.0;
pub use viewport::{MAX_ZOOM, MIN_ZOOM, Viewport, ViewportChange};

/// Something the user did on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub enum FlowChange {
    /// A node was moved, pressed, hovered or pulled from.
    Node(NodeChange),
    /// The view panned, zoomed or was resized.
    Viewport(ViewportChange),
    /// The user plugged a child into a parent.
    Connect(Connection),
    /// The user clicked a node, an edge or the empty canvas.
    Select(Selection),
    /// The user pressed Delete or Backspace with something selected.
    Delete(Deletion),
}

impl FlowChange {
    /// Applies the change to your state.
    pub fn apply(&self, nodes: &mut Vec<Node>, edges: &mut Vec<Edge>, viewport: &mut Viewport) {
        match self {
            FlowChange::Node(change) => change.apply(nodes),
            FlowChange::Viewport(change) => viewport.apply(*change),
            FlowChange::Connect(connection) => connection.apply(edges),
            FlowChange::Select(selection) => selection.apply(nodes, edges),
            FlowChange::Delete(deletion) => deletion.apply(nodes, edges),
        }
    }
}

/// Where a part of the canvas reports what the user did.
pub(crate) type OnChange<S> = Rc<dyn Fn(&mut S, FlowChange)>;

/// An edge's id and its curve: start, two control points and end.
pub(crate) type Curve = (String, [[f32; 2]; 4]);

/// Draws one node's content, in place of its label.
type NodeContent<'a> = Box<dyn Fn(&Node) -> El + 'a>;

/// A flow canvas being described. Make one with [`flow`] and finish it with [`Flow::build`].
pub struct Flow<'a> {
    nodes: &'a [Node],
    edges: &'a [Edge],
    viewport: Viewport,
    background: Background,
    theme: Theme,
    node_content: Option<NodeContent<'a>>,
    controls: bool,
    minimap: bool,
    rules: Rules,
}

/// The flow canvas: a background, edges, and draggable nodes on top. Drag the empty canvas or
/// scroll to pan; pinch or Ctrl + wheel to zoom. Hover a node and drag from one of its dots to
/// another node to plug that one in as a child.
///
/// Dark, with a dot background, unless you say otherwise.
pub fn flow<'a>(nodes: &'a [Node], edges: &'a [Edge], viewport: Viewport) -> Flow<'a> {
    Flow {
        nodes,
        edges,
        viewport,
        background: Background::default(),
        theme: Theme::default(),
        node_content: None,
        controls: false,
        minimap: false,
        rules: Rules::default(),
    }
}

impl<'a> Flow<'a> {
    /// What to paint behind the nodes. Dots by default.
    pub fn background(mut self, background: Background) -> Self {
        self.background = background;
        self
    }

    /// The colours and measurements to draw with. [`Theme::dark`] by default.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Draw each node's content yourself, in place of its label. It is centred in the node's
    /// box, which keeps its [`Node::size`]. Buttons and other controls in it take their own
    /// clicks; dragging anywhere else still moves the node.
    pub fn node_content(mut self, content: impl Fn(&Node) -> El + 'a) -> Self {
        self.node_content = Some(Box::new(content));
        self
    }

    /// Show zoom in, zoom out and fit view buttons in the bottom-left corner.
    pub fn controls(mut self) -> Self {
        self.controls = true;
        self
    }

    /// Show an overview of the flow in the bottom-right corner. Click or drag it to move
    /// the view.
    pub fn minimap(mut self) -> Self {
        self.minimap = true;
        self
    }

    /// Limit which connections the user can make, such as [`Rules::tree`]. A connection
    /// that is not allowed is dropped without reaching `on_change`.
    pub fn rules(mut self, rules: Rules) -> Self {
        self.rules = rules;
        self
    }

    /// The element to put in your view. `on_change` receives what the user did; apply it to
    /// your state, usually with [`FlowChange::apply`].
    pub fn build<S: 'static>(self, on_change: impl Fn(&mut S, FlowChange) + 'static) -> El {
        build(self, Rc::new(on_change))
    }
}

fn build<S: 'static>(flow: Flow<'_>, on_change: OnChange<S>) -> El {
    let Flow { nodes, edges, viewport, background, theme, node_content, controls, minimap, rules } =
        flow;
    let minimap = (minimap && viewport.size[1] > 0.0)
        .then(|| minimap::minimap(nodes, viewport, theme, on_change.clone()))
        .flatten();
    let checked: OnChange<S> = {
        let (on_change, edges) = (on_change.clone(), edges.to_vec());
        Rc::new(move |state, change| match &change {
            FlowChange::Connect(connection) if !rules.allows(connection, &edges) => {}
            _ => on_change(state, change),
        })
    };
    let buttons = (controls && viewport.size[1] > 0.0)
        .then(|| controls::controls(nodes, viewport, theme, on_change.clone()));
    let resize = on_change.clone();
    let labels = edge::labels(edges, nodes, viewport, theme, on_change.clone());
    let (pan, scroll, zoom) = (on_change.clone(), on_change.clone(), on_change.clone());
    let connecting = nodes.iter().any(|n| n.connecting.is_some());
    let all: Rc<[Node]> = nodes.into();
    let curves = edge::curves(edges, nodes);
    let selection_box = viewport.selecting.map(|[a, b]| {
        el().key("selection-box")
            .motion(rune::Spring::NONE)
            .absolute(a[0].min(b[0]), a[1].min(b[1]))
            .size((a[0] - b[0]).abs(), (a[1] - b[1]).abs())
            .fill(theme.selected.alpha(0.12))
            .border(1.0, theme.selected)
    });
    let (boxed_nodes, boxed_edges) = (all.clone(), edges.to_vec());
    let background = background
        .into_el(viewport, &theme)
        .cursor(if viewport.selecting.is_some() {
            Cursor::Crosshair
        } else if viewport.dragging() {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        })
        .on_drag(move |state: &mut S, drag: &mut Drag, tx| {
            let mods = tx.mods();
            if drag.phase == Phase::Down && mods.shift {
                drag.data = 1.0;
            }
            if drag.data == 1.0 {
                let from = [drag.start_x, drag.start_y];
                let to = [drag.x, drag.y];
                let corners = (drag.phase != Phase::Up).then_some([from, to]);
                let change = ViewportChange::Selecting { corners };
                pan(state, FlowChange::Viewport(change));
                let boxed = drag.phase == Phase::Up
                    && !drag.cancelled()
                    && drag.dx.hypot(drag.dy) >= CLICK_SLOP;
                if boxed {
                    let flow =
                        |p: [f32; 2]| [0, 1].map(|i| (p[i] - viewport.offset[i]) / viewport.zoom);
                    let (a, b) = (flow(from), flow(to));
                    let min = [a[0].min(b[0]), a[1].min(b[1])];
                    let max = [a[0].max(b[0]), a[1].max(b[1])];
                    let selection = Selection::within(min, max, &boxed_nodes, &boxed_edges);
                    pan(state, FlowChange::Select(selection));
                    return;
                }
                if drag.phase == Phase::Up
                    && !drag.cancelled()
                    && let Some(id) = edge::hit(&curves, viewport, to)
                {
                    let selection = Selection::ToggleEdge(id.to_owned());
                    pan(state, FlowChange::Select(selection));
                }
                return;
            }
            let change = match drag.phase {
                Phase::Down => ViewportChange::Grab,
                Phase::Move => ViewportChange::DragTo { travel: [drag.dx, drag.dy] },
                Phase::Up => ViewportChange::Release,
            };
            pan(state, FlowChange::Viewport(change));
            let clicked =
                drag.phase == Phase::Up && !drag.cancelled() && drag.dx.hypot(drag.dy) < CLICK_SLOP;
            if clicked {
                let selection = match edge::hit(&curves, viewport, [drag.x, drag.y]) {
                    Some(id) if mods.cmd => Some(Selection::ToggleEdge(id.to_owned())),
                    Some(id) => Some(Selection::Edge(id.to_owned())),
                    None => (!mods.cmd).then_some(Selection::Nothing),
                };
                if let Some(selection) = selection {
                    pan(state, FlowChange::Select(selection));
                }
            }
        });
    let deletion = Deletion::selected(nodes, edges);
    let delete = on_change.clone();
    col()
        .w_full()
        .h_full()
        .clip_rounded(0.0)
        .on_layout(move |state: &mut S, [_, _, width, height]| {
            let size = [width, height];
            if size != viewport.size {
                let change = ViewportChange::Resized { size };
                resize(state, FlowChange::Viewport(change));
            }
        })
        .focusable(true)
        .no_focus_ring()
        .on_key(move |state: &mut S, event, _| {
            if !matches!(event.key, Key::Delete | Key::Backspace) {
                return false;
            }
            let Some(deletion) = deletion.clone() else {
                return false;
            };
            delete(state, FlowChange::Delete(deletion));
            true
        })
        .on_wheel(move |state: &mut S, event, _| {
            let by = [event.dx, event.dy];
            scroll(state, FlowChange::Viewport(ViewportChange::Scroll { by }));
            true
        })
        .on_magnify(move |state: &mut S, event, _| {
            let change = ViewportChange::Zoom { at: [event.x, event.y], factor: 1.0 + event.delta };
            zoom(state, FlowChange::Viewport(change));
            true
        })
        .child(background)
        .child(edge::layer(edges, nodes, viewport, [theme.edge, theme.selected], theme.edge_width))
        .children(labels)
        .children(nodes.iter().map(|node| {
            let handles = if !node.ports.is_empty() {
                Vec::new()
            } else if node.hovered || connecting {
                Side::ALL.to_vec()
            } else {
                parent_sides(&node.id, nodes, edges)
            };
            let content = node_content.as_ref().map(|draw| draw(node));
            node.to_el(viewport, theme, content, &handles, all.clone(), checked.clone())
        }))
        .children(selection_box)
        .children(buttons)
        .children(minimap)
}

/// The sides of a node that drawn edges leave from. Children share a side's dot.
fn parent_sides(id: &str, nodes: &[Node], edges: &[Edge]) -> Vec<Side> {
    let drawn = |e: &&Edge| e.source == id && nodes.iter().any(|n| n.id == e.target);
    Side::ALL
        .into_iter()
        .filter(|&side| edges.iter().filter(drawn).any(|e| e.source_side == side))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, KeyEvent, MagnifyEvent, Mods, Runtime, WheelEvent};

    fn click(rt: &mut Runtime<State>, x: f32, y: f32) {
        rt.pointer_move(x, y);
        settle(rt);
        rt.pointer_down(x, y);
        settle(rt);
        rt.pointer_up(x, y);
        settle(rt);
    }

    fn press(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent { key, mods: Mods::default() });
        settle(rt);
    }

    fn hold(rt: &mut Runtime<State>, mods: Mods) {
        rt.physical_input(rune::PhysicalInput::Modifiers(mods));
    }

    const SHIFT: Mods = Mods { shift: true, cmd: false, alt: false, ctrl: false, logo: false };

    fn selected(rt: &Runtime<State>) -> Vec<&str> {
        let nodes = rt.state.nodes.iter().filter(|n| n.selected);
        nodes.map(|n| n.id.as_str()).collect()
    }

    #[test]
    fn shift_click_gathers_nodes_that_then_move_and_delete_together() {
        let mut rt = pair();
        click(&mut rt, 90.0, 85.0);
        hold(&mut rt, SHIFT);
        click(&mut rt, 250.0, 185.0);
        assert_eq!(selected(&rt), ["a", "b"]);
        hold(&mut rt, Mods::default());

        drag_from(&mut rt, (90.0, 85.0), (110.0, 75.0));
        assert_eq!(rt.state.nodes[0].position, [60.0, 50.0]);
        assert_eq!(rt.state.nodes[1].position, [220.0, 150.0]);
        assert_eq!(selected(&rt), ["a", "b"]);

        press(&mut rt, Key::Delete);
        assert!(rt.state.nodes.is_empty());
    }

    #[test]
    fn shift_click_takes_a_node_out_and_a_plain_click_narrows() {
        let mut rt = pair();
        click(&mut rt, 90.0, 85.0);
        hold(&mut rt, SHIFT);
        click(&mut rt, 250.0, 185.0);
        click(&mut rt, 90.0, 85.0);
        assert_eq!(selected(&rt), ["b"]);
        click(&mut rt, 90.0, 85.0);
        hold(&mut rt, Mods::default());
        click(&mut rt, 250.0, 185.0);
        assert_eq!(selected(&rt), ["b"]);
    }

    #[test]
    fn shift_drag_boxes_a_selection_without_panning() {
        let mut rt = pair();
        rt.update(|s, _| s.edges.push(Edge::new("e", "a", "b")));
        settle(&mut rt);
        hold(&mut rt, SHIFT);
        rt.pointer_move(20.0, 30.0);
        rt.pointer_down(20.0, 30.0);
        settle(&mut rt);
        rt.pointer_move(220.0, 180.0);
        settle(&mut rt);
        assert!(rt.find("selection-box").is_some());
        rt.pointer_up(220.0, 180.0);
        settle(&mut rt);
        assert_eq!(selected(&rt), ["a", "b"]);
        assert!(rt.state.edges[0].selected);
        assert_eq!(rt.state.viewport.offset, [0.0, 0.0]);
        assert_eq!(rt.find("selection-box"), None);
    }

    /// Presses at `from` and drags to `to` with frames between.
    fn drag_from(rt: &mut Runtime<State>, from: (f32, f32), to: (f32, f32)) {
        rt.pointer_move(from.0, from.1);
        rt.pointer_down(from.0, from.1);
        settle(rt);
        rt.pointer_move(to.0, to.1);
        settle(rt);
        rt.pointer_up(to.0, to.1);
        settle(rt);
    }

    #[test]
    fn clicking_the_minimap_moves_the_view_without_touching_the_flow() {
        fn with_minimap(s: &State, _: &mut Cx<State>) -> El {
            flow(&s.nodes, &s.edges, s.viewport).minimap().build(|s: &mut State, change| {
                change.apply(&mut s.nodes, &mut s.edges, &mut s.viewport)
            })
        }
        let state = State {
            nodes: vec![Node::new("a", [40.0, 60.0], "A").size(100.0, 50.0)],
            edges: Vec::new(),
            viewport: Viewport::default(),
        };
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new(state, with_minimap, (400.0, 300.0), env);
        rt.frame(0.0);
        settle(&mut rt);
        rt.update(|s, _| s.viewport.offset = [900.0, 900.0]);
        settle(&mut rt);
        let (x, y) = rt.find("flow-minimap").unwrap();
        click(&mut rt, x, y);
        assert_eq!(rt.find("node-a"), Some((200.0, 150.0)));
        assert_eq!(rt.state.nodes[0].position, [40.0, 60.0]);
        assert!(!rt.state.nodes[0].selected);
    }

    #[test]
    fn the_buttons_zoom_and_fit() {
        fn with_controls(s: &State, _: &mut Cx<State>) -> El {
            flow(&s.nodes, &s.edges, s.viewport).controls().build(|s: &mut State, change| {
                change.apply(&mut s.nodes, &mut s.edges, &mut s.viewport)
            })
        }
        let state = State {
            nodes: vec![Node::new("a", [40.0, 60.0], "A").size(100.0, 50.0)],
            edges: Vec::new(),
            viewport: Viewport::default(),
        };
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new(state, with_controls, (400.0, 300.0), env);
        rt.frame(0.0);
        settle(&mut rt);
        assert_eq!(rt.state.viewport.size, [400.0, 300.0]);
        let button = |rt: &mut Runtime<State>, key: &str| {
            let (x, y) = rt.find(key).unwrap();
            click(rt, x, y);
        };
        button(&mut rt, "flow-zoom-in");
        assert_eq!(rt.state.viewport.zoom, 1.2);
        let middle = rt.state.viewport.to_screen([200.0, 150.0]);
        assert!((middle[0] - 200.0).abs() < 0.01 && (middle[1] - 150.0).abs() < 0.01);
        button(&mut rt, "flow-zoom-out");
        assert!((rt.state.viewport.zoom - 1.0).abs() < 0.001);
        rt.update(|s, _| s.viewport.offset = [900.0, 900.0]);
        settle(&mut rt);
        button(&mut rt, "flow-fit");
        assert_eq!(rt.find("node-a"), Some((200.0, 150.0)));
    }

    #[test]
    fn delete_removes_the_clicked_node_and_its_edges() {
        let mut rt = pair();
        rt.update(|s, _| s.edges.push(Edge::new("e", "a", "b")));
        settle(&mut rt);
        click(&mut rt, 90.0, 85.0);
        assert!(rt.state.nodes[0].selected && !rt.state.nodes[1].selected);
        press(&mut rt, Key::Delete);
        assert_eq!(rt.state.nodes.len(), 1);
        assert_eq!(rt.state.nodes[0].id, "b");
        assert!(rt.state.edges.is_empty());
    }

    #[test]
    fn backspace_removes_only_the_clicked_edge() {
        let mut rt = pair();
        rt.update(|s, _| s.edges.push(Edge::new("e", "a", "b")));
        settle(&mut rt);
        click(&mut rt, 170.0, 135.0);
        assert!(rt.state.edges[0].selected);
        press(&mut rt, Key::Backspace);
        assert!(rt.state.edges.is_empty());
        assert_eq!(rt.state.nodes.len(), 2);
    }

    #[test]
    fn clicking_a_label_selects_its_edge() {
        let mut rt = pair();
        rt.update(|s, _| s.edges.push(Edge::new("e", "a", "b").label("owns")));
        settle(&mut rt);
        assert_eq!(rt.find("label-e"), Some((170.0, 135.0)));
        let (x, y) = rt.find("label-e").unwrap();
        click(&mut rt, x + 15.0, y);
        assert!(rt.state.edges[0].selected);
    }

    #[test]
    fn clicking_the_empty_canvas_deselects_but_panning_does_not() {
        let mut rt = pair();
        click(&mut rt, 90.0, 85.0);
        rt.pointer_down(350.0, 40.0);
        settle(&mut rt);
        rt.pointer_move(360.0, 50.0);
        rt.pointer_up(360.0, 50.0);
        settle(&mut rt);
        assert!(rt.state.nodes[0].selected);
        click(&mut rt, 350.0, 40.0);
        assert!(!rt.state.nodes[0].selected);
        press(&mut rt, Key::Delete);
        assert_eq!(rt.state.nodes.len(), 2);
    }

    struct State {
        nodes: Vec<Node>,
        edges: Vec<Edge>,
        viewport: Viewport,
    }

    fn view(s: &State, _: &mut Cx<State>) -> El {
        flow(&s.nodes, &s.edges, s.viewport).build(|s: &mut State, change| {
            change.apply(&mut s.nodes, &mut s.edges, &mut s.viewport)
        })
    }

    #[test]
    fn a_control_in_custom_content_takes_its_own_clicks() {
        fn custom(s: &State, _: &mut Cx<State>) -> El {
            flow(&s.nodes, &s.edges, s.viewport)
                .node_content(|node| {
                    rune::el()
                        .key(format!("button-{}", node.id))
                        .size(40.0, 20.0)
                        .on_press(|s: &mut State| s.nodes[0].label = "pressed".into())
                })
                .build(|s: &mut State, change| {
                    change.apply(&mut s.nodes, &mut s.edges, &mut s.viewport)
                })
        }
        let state = State {
            nodes: vec![Node::new("a", [40.0, 60.0], "A").size(100.0, 50.0)],
            edges: Vec::new(),
            viewport: Viewport::default(),
        };
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new(state, custom, (400.0, 300.0), env);
        rt.frame(0.0);
        let (x, y) = rt.find("button-a").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        settle(&mut rt);
        rt.pointer_up(x, y);
        settle(&mut rt);
        assert_eq!(rt.state.nodes[0].label, "pressed");
        assert_eq!(rt.state.nodes[0].position, [40.0, 60.0]);
    }

    /// One 100 by 50 node at (40, 60), so its centre is (90, 85).
    fn runtime() -> Runtime<State> {
        let state = State {
            nodes: vec![Node::new("a", [40.0, 60.0], "A").size(100.0, 50.0)],
            edges: Vec::new(),
            viewport: Viewport::default(),
        };
        let env = Env { system_dark: true, scale: 1.0 };
        let mut runtime = Runtime::new(state, view, (400.0, 300.0), env);
        runtime.frame(0.0);
        runtime
    }

    fn settle(runtime: &mut Runtime<State>) {
        for _ in 0..60 {
            runtime.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn a_node_is_drawn_at_its_position() {
        assert_eq!(runtime().find("node-a"), Some((90.0, 85.0)));
    }

    #[test]
    fn dots_show_only_on_the_parent_side() {
        fn linked(s: &State, _: &mut Cx<State>) -> El {
            let edges = [
                Edge::new("e", "a", "b").sides(Side::Bottom, Side::Left),
                Edge::new("broken", "b", "gone"),
            ];
            flow(&s.nodes, &edges, s.viewport).build(|_: &mut State, _| {})
        }
        let state = State {
            nodes: vec![
                Node::new("a", [40.0, 60.0], "A").size(100.0, 50.0),
                Node::new("b", [200.0, 160.0], "B").size(100.0, 50.0),
            ],
            edges: Vec::new(),
            viewport: Viewport::default(),
        };
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new(state, linked, (400.0, 300.0), env);
        rt.frame(0.0);
        assert_eq!(rt.find("handle-Bottom-a"), Some((90.0, 110.0)));
        for side in Side::ALL {
            if side != Side::Bottom {
                assert_eq!(rt.find(&format!("handle-{side:?}-a")), None);
            }
            assert_eq!(rt.find(&format!("handle-{side:?}-b")), None);
        }
    }

    #[test]
    fn dragging_moves_the_node_with_the_pointer() {
        let mut rt = runtime();
        rt.pointer_down(50.0, 70.0);
        for step in 1..=10 {
            rt.pointer_move(50.0 + 10.0 * step as f32, 70.0 + 5.0 * step as f32);
            rt.frame(1.0 / 60.0);
        }
        rt.pointer_up(150.0, 120.0);
        settle(&mut rt);
        assert_eq!(rt.state.nodes[0].position, [140.0, 110.0]);
        assert_eq!(rt.find("node-a"), Some((190.0, 135.0)));
    }

    #[test]
    fn several_moves_between_frames_do_not_add_up() {
        let mut rt = runtime();
        rt.pointer_down(50.0, 70.0);
        rt.pointer_move(80.0, 70.0);
        rt.pointer_move(110.0, 70.0);
        rt.pointer_up(110.0, 70.0);
        settle(&mut rt);
        assert_eq!(rt.state.nodes[0].position, [100.0, 60.0]);
    }

    #[test]
    fn the_cursor_shows_the_node_can_be_dragged() {
        let mut rt = runtime();
        rt.pointer_move(300.0, 250.0);
        assert_eq!(rt.cursor(), Cursor::Grab);
        rt.pointer_move(50.0, 70.0);
        assert_eq!(rt.cursor(), Cursor::Grab);
        rt.pointer_down(50.0, 70.0);
        settle(&mut rt);
        assert_eq!(rt.cursor(), Cursor::Grabbing);
        rt.pointer_move(80.0, 90.0);
        settle(&mut rt);
        assert_eq!(rt.cursor(), Cursor::Grabbing);
        rt.pointer_up(80.0, 90.0);
        settle(&mut rt);
        assert_eq!(rt.cursor(), Cursor::Grab);
    }

    #[test]
    fn dragging_the_empty_canvas_pans() {
        let mut rt = runtime();
        rt.pointer_down(300.0, 250.0);
        rt.frame(0.0);
        assert_eq!(rt.cursor(), Cursor::Grabbing);
        rt.pointer_move(310.0, 240.0);
        rt.pointer_move(330.0, 220.0);
        rt.pointer_up(330.0, 220.0);
        settle(&mut rt);
        assert_eq!(rt.state.viewport.offset, [30.0, -30.0]);
        assert!(!rt.state.viewport.dragging());
        assert_eq!(rt.state.nodes[0].position, [40.0, 60.0]);
        assert_eq!(rt.find("node-a"), Some((120.0, 55.0)));
    }

    #[test]
    fn scrolls_between_frames_add_up_even_over_a_node() {
        let mut rt = runtime();
        rt.wheel_event(WheelEvent::new(0.0, 10.0).at(90.0, 85.0));
        rt.wheel_event(WheelEvent::new(5.0, 10.0).at(90.0, 85.0));
        settle(&mut rt);
        assert_eq!(rt.state.viewport.offset, [5.0, 20.0]);
    }

    #[test]
    fn nodes_move_with_the_edges_on_the_very_next_frame() {
        let mut rt = runtime();
        let at = |rt: &Runtime<State>, key: &str| rt.presented(key).unwrap().0;
        let before = at(&rt, "node-a");
        for step in 1..=3 {
            rt.wheel_event(WheelEvent::new(0.0, 40.0).at(300.0, 250.0));
            rt.frame(1.0 / 60.0);
            let now = at(&rt, "node-a");
            assert_eq!(now[1], before[1] + 40.0 * step as f32, "frame {step}");
        }
    }

    #[test]
    fn a_pinch_zooms_about_the_pointer() {
        let mut rt = runtime();
        rt.magnify_event(MagnifyEvent::new(1.0).at(40.0, 60.0));
        settle(&mut rt);
        assert_eq!(rt.state.viewport.zoom, 2.0);
        assert_eq!(rt.state.viewport.to_screen([40.0, 60.0]), [40.0, 60.0]);
    }

    #[test]
    fn a_node_follows_the_pointer_when_zoomed() {
        let mut rt = runtime();
        rt.magnify_event(MagnifyEvent::new(1.0).at(0.0, 0.0));
        settle(&mut rt);
        rt.pointer_down(250.0, 200.0);
        rt.frame(0.0);
        rt.pointer_move(310.0, 220.0);
        rt.frame(0.0);
        rt.pointer_up(310.0, 220.0);
        settle(&mut rt);
        assert_eq!(rt.state.nodes[0].position, [70.0, 70.0]);
        assert_eq!(rt.state.viewport.offset, [0.0, 0.0]);
    }

    /// "a" covers (40, 60) to (140, 110); "b" covers (200, 160) to (300, 210).
    fn pair() -> Runtime<State> {
        let mut rt = runtime();
        rt.update(|s, _| {
            s.nodes.push(Node::new("b", [200.0, 160.0], "B").size(100.0, 50.0));
        });
        settle(&mut rt);
        rt
    }

    /// Hovers node "a", moves to its dot at `from`, drags in two steps with frames between,
    /// and releases at `to`.
    fn drag(rt: &mut Runtime<State>, from: (f32, f32), to: (f32, f32)) {
        let (x, y) = rt.find("node-a").unwrap();
        rt.pointer_move(x, y);
        settle(rt);
        rt.pointer_move(from.0, from.1);
        settle(rt);
        rt.pointer_down(from.0, from.1);
        settle(rt);
        rt.pointer_move((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        settle(rt);
        rt.pointer_move(to.0, to.1);
        settle(rt);
        rt.pointer_up(to.0, to.1);
        settle(rt);
    }

    #[test]
    fn hovering_a_node_shows_all_its_dots() {
        let mut rt = pair();
        assert_eq!(rt.find("handle-Right-a"), None);
        rt.pointer_move(90.0, 85.0);
        settle(&mut rt);
        for side in Side::ALL {
            assert!(rt.find(&format!("handle-{side:?}-a")).is_some());
        }
        rt.pointer_move(146.0, 85.0);
        settle(&mut rt);
        assert!(rt.find("handle-Right-a").is_some());
        assert_eq!(rt.cursor(), Cursor::Crosshair);
        rt.pointer_move(350.0, 40.0);
        settle(&mut rt);
        assert_eq!(rt.find("handle-Right-a"), None);
    }

    #[test]
    fn dragging_a_dot_onto_a_node_plugs_it_in() {
        let mut rt = pair();
        drag(&mut rt, (140.0, 85.0), (210.0, 185.0));
        let expected = Edge::new("a-b", "a", "b").sides(Side::Right, Side::Left);
        assert_eq!(rt.state.edges, [expected]);
        assert_eq!(rt.state.nodes[0].position, [40.0, 60.0]);
        assert!(rt.state.nodes.iter().all(|n| n.connecting.is_none()));

        drag(&mut rt, (90.0, 110.0), (250.0, 165.0));
        let moved = Edge::new("a-b", "a", "b").sides(Side::Bottom, Side::Top);
        assert_eq!(rt.state.edges, [moved]);
    }

    #[test]
    fn a_forbidden_connection_is_dropped() {
        fn no_loops(s: &State, _: &mut Cx<State>) -> El {
            flow(&s.nodes, &s.edges, s.viewport)
                .rules(Rules { loops: false, ..Rules::default() })
                .build(|s: &mut State, change| {
                    change.apply(&mut s.nodes, &mut s.edges, &mut s.viewport)
                })
        }
        let state = State {
            nodes: vec![
                Node::new("a", [40.0, 60.0], "A").size(100.0, 50.0),
                Node::new("b", [200.0, 160.0], "B").size(100.0, 50.0),
            ],
            edges: vec![Edge::new("ba", "b", "a")],
            viewport: Viewport::default(),
        };
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new(state, no_loops, (400.0, 300.0), env);
        rt.frame(0.0);
        drag(&mut rt, (140.0, 85.0), (210.0, 185.0));
        assert_eq!(rt.state.edges.len(), 1);
        assert!(rt.state.nodes.iter().all(|n| n.connecting.is_none()));
    }

    #[test]
    fn releasing_on_nothing_or_on_itself_connects_nothing() {
        let mut rt = pair();
        drag(&mut rt, (140.0, 85.0), (350.0, 40.0));
        drag(&mut rt, (140.0, 85.0), (90.0, 85.0));
        assert!(rt.state.edges.is_empty());
        assert!(rt.state.nodes.iter().all(|n| n.connecting.is_none()));
    }

    #[test]
    fn connecting_works_when_zoomed() {
        let mut rt = pair();
        rt.magnify_event(MagnifyEvent::new(-0.5).at(0.0, 0.0));
        settle(&mut rt);
        drag(&mut rt, (70.0, 42.5), (105.0, 92.5));
        assert_eq!(rt.state.edges.len(), 1);
        assert_eq!(rt.state.edges[0].target_side, Side::Left);
    }

    #[test]
    fn a_click_does_not_move_the_node() {
        let mut rt = runtime();
        rt.pointer_down(50.0, 70.0);
        rt.pointer_up(50.0, 70.0);
        settle(&mut rt);
        assert_eq!(rt.state.nodes[0].position, [40.0, 60.0]);
    }

    /// "a" has two outputs on its right side; "b" has two inputs on its left.
    fn ported() -> Runtime<State> {
        let mut rt = runtime();
        rt.update(|s, _| {
            s.nodes = vec![
                Node::new("a", [40.0, 60.0], "A")
                    .size(100.0, 60.0)
                    .port(Port::input("in"))
                    .port(Port::output("pass"))
                    .port(Port::output("fail")),
                Node::new("b", [200.0, 160.0], "B")
                    .size(100.0, 60.0)
                    .port(Port::input("one"))
                    .port(Port::input("two"))
                    .port(Port::output("out")),
            ];
        });
        settle(&mut rt);
        rt
    }

    #[test]
    fn ports_sharing_a_side_are_spaced_evenly_and_replace_the_side_dots() {
        let mut rt = ported();
        assert_eq!(rt.find("port-pass-a"), Some((140.0, 80.0)));
        assert_eq!(rt.find("port-fail-a"), Some((140.0, 100.0)));
        assert_eq!(rt.find("port-in-a"), Some((40.0, 90.0)));
        rt.pointer_move(90.0, 90.0);
        settle(&mut rt);
        assert_eq!(rt.find("handle-Right-a"), None);
    }

    #[test]
    fn dragging_from_an_output_joins_the_nearest_input() {
        let mut rt = ported();
        drag_from(&mut rt, (140.0, 100.0), (205.0, 200.0));
        let expected = Edge::new("a-b", "a", "b").source_port("fail").target_port("two");
        assert_eq!(rt.state.edges, [expected]);
        drag_from(&mut rt, (140.0, 80.0), (205.0, 200.0));
        drag_from(&mut rt, (140.0, 80.0), (205.0, 200.0));
        assert_eq!(rt.state.edges.len(), 2);
        assert_eq!(rt.state.edges[1].source_port.as_deref(), Some("pass"));
    }

    #[test]
    fn an_input_pulls_nothing() {
        let mut rt = ported();
        drag_from(&mut rt, (40.0, 90.0), (250.0, 190.0));
        assert!(rt.state.edges.is_empty());
    }

    #[test]
    fn a_node_with_no_input_takes_no_connection() {
        let mut rt = ported();
        rt.update(|s, _| s.nodes[1].ports.retain(|p| p.kind == PortKind::Output));
        settle(&mut rt);
        drag_from(&mut rt, (140.0, 80.0), (250.0, 190.0));
        assert!(rt.state.edges.is_empty());
    }
}
