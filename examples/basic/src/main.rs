//! `cargo run -p basic` opens the window; `-- --snap basic.png` renders it headless.

#![forbid(unsafe_code)]

use rune::tok::type_;
use rune::{AppSpec, Cx, El, col, text};
use rune_flow::{Background, Edge, Node, Port, Pull, Rules, Side, Theme, Viewport};

struct State {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    viewport: Viewport,
    theme: Theme,
}

impl Default for State {
    fn default() -> Self {
        State {
            nodes: vec![
                Node::new("main", [180.0, 190.0], "Main").size(160.0, 64.0).kind("titled"),
                Node::new("a", [580.0, 120.0], "Child A"),
                Node::new("b", [580.0, 240.0], "Child B"),
                Node::new("c", [370.0, 420.0], "Child C"),
                Node::new("check", [90.0, 380.0], "Check")
                    .size(180.0, 76.0)
                    .port(Port::input("in"))
                    .port(Port::output("pass").label("pass"))
                    .port(Port::output("fail").label("fail")),
            ],
            edges: vec![
                Edge::new("main-a", "main", "a").label("owns"),
                Edge::new("main-b", "main", "b"),
                Edge::new("main-c", "main", "c").sides(Side::Bottom, Side::Left),
                Edge::new("check-c", "check", "c").source_port("pass"),
            ],
            viewport: Viewport::default(),
            theme: Theme::dark(),
        }
    }
}

/// An example of custom node content: "titled" nodes get a heading and a line under it.
fn node_content(node: &Node, theme: Theme) -> El {
    let title = text(node.label.clone()).font(type_::BODY).color(theme.text);
    if node.kind != "titled" {
        return title;
    }
    col()
        .center()
        .gap(4.0)
        .child(title)
        .child(text("3 children").font(type_::BODY).color(theme.text.alpha(0.65)))
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let theme = s.theme;
    rune_flow::flow(&s.nodes, &s.edges, s.viewport)
        .background(Background::dots())
        .theme(theme)
        .node_content(move |node| node_content(node, theme))
        .rules(Rules::default())
        .controls()
        .minimap()
        .build(|s: &mut State, change| change.apply(&mut s.nodes, &mut s.edges, &mut s.viewport))
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("controls", |s| s.viewport.size = [900.0, 600.0]),
            ("light", |s| s.theme = Theme::light()),
            ("selected", |s| {
                s.nodes[1].selected = true;
                s.edges[2].selected = true;
            }),
            ("boxing", |s| {
                s.viewport.selecting = Some([[540.0, 90.0], [780.0, 310.0]]);
                s.nodes[1].selected = true;
                s.nodes[2].selected = true;
            }),
            ("zoomed", |s| s.viewport = Viewport::new([-200.0, -150.0], 1.6)),
            ("connecting", |s| {
                let pull = Pull { side: Side::Right, port: None, to: [640.0, 360.0] };
                s.nodes[3].connecting = Some(pull);
            }),
        ],
        ..AppSpec::new("rune-flow", (900.0, 600.0), State::default, view)
    });
}
