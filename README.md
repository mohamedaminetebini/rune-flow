# rune-flow

A node-based editor for [Rune](https://github.com/anomalyco/rune), the GPU-rendered Rust UI
framework. Inspired by [React Flow](https://reactflow.dev); not affiliated with it or with Rune.

![A flow with four nodes, labelled edges, zoom buttons and a minimap](docs/screenshot.png)

Your app owns the nodes, edges and viewport. The canvas draws them and tells you what the user
did; you decide what changes.

- Drag nodes; pan, scroll and pinch to zoom
- Pull a connection from a node's dot, with rules such as "no loops" or "strict tree"
- Click, Shift-click or box-select; delete with the keyboard
- Curved edges with labels, arrowheads and dashes
- Named input and output ports on nodes
- Save and load with `serde` (optional feature)
- Your own element inside each node
- Dot, line, cross, solid or custom backgrounds; dark, light or custom themes
- Zoom buttons and a minimap

**Status:** early (0.1). The API may change between minor versions.

## Install

Rune is not on crates.io under this name, so both come from Git. Put this in your `Cargo.toml`:

```toml
[dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
rune-flow = { git = "https://github.com/mohamedaminetebini/rune-flow" }

# Cargo does not pass on a dependency's patches, so Rune's must be repeated in your
# workspace root, at the same `rev`.
[patch.crates-io]
winit = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
sctk-adwaita = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
parley_engine = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
wgpu-hal = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
naga = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
accesskit_windows = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
accesskit_macos = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
accesskit_atspi_common = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
accesskit_unix = { git = "https://github.com/anomalyco/rune", rev = "f867e3f6aa9c0ec9148e981f97207144d67ebf65" }
```

Your `rune` revision must match the one `rune-flow` uses, or Cargo builds two copies of Rune
and their types will not fit together. See also Rune's
[Depending on Rune](https://github.com/anomalyco/rune/blob/f867e3f6aa9c0ec9148e981f97207144d67ebf65/crates/rune/README.md#depending-on-rune)
for toolchain requirements.

## Quick start

```rust,no_run
use rune::{AppSpec, Cx, El};
use rune_flow::{Edge, Node, Viewport, flow};

struct State {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    viewport: Viewport,
}

impl Default for State {
    fn default() -> Self {
        State {
            nodes: vec![
                Node::new("a", [80.0, 120.0], "Start"),
                Node::new("b", [360.0, 220.0], "Finish"),
            ],
            edges: vec![Edge::new("a-b", "a", "b").label("then")],
            viewport: Viewport::default(),
        }
    }
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    flow(&state.nodes, &state.edges, state.viewport)
        .controls()
        .minimap()
        .build(|state: &mut State, change| {
            change.apply(&mut state.nodes, &mut state.edges, &mut state.viewport)
        })
}

fn main() {
    rune::run(AppSpec::new("My flow", (900.0, 600.0), State::default, view));
}
```

## How it works

Every user action arrives at your `build` callback as a [`FlowChange`](./crates/rune-flow/src/lib.rs):

| Change | When |
| --- | --- |
| `Node` | A node was moved, pressed, hovered, or a connection pulled from it |
| `Viewport` | The view panned, zoomed or was resized |
| `Connect` | A connection was made, and your `Rules` allow it |
| `Select` | Something was clicked or box-selected |
| `Delete` | Delete or Backspace was pressed with a selection |

`FlowChange::apply` does the usual thing. Match on the change first to veto it, record undo
history or save:

```rust,ignore
.build(|state: &mut State, change| {
    if let FlowChange::Delete(deletion) = &change {
        state.undo.push((state.nodes.clone(), state.edges.clone()));
    }
    change.apply(&mut state.nodes, &mut state.edges, &mut state.viewport)
})
```

Apply the `Node` and `Viewport` changes even if you ignore others: dragging and hovering
depend on them.

### Custom nodes

```rust,ignore
flow(&state.nodes, &state.edges, state.viewport)
    .node_content(|node| match node.kind.as_str() {
        "task" => task_card(node),
        _ => rune::text(node.label.clone()),
    })
```

The node keeps its `size`. Buttons inside it take their own clicks.

### Ports

Without ports, edges attach to the middle of any side. Give a node ports to name the places:

```rust,ignore
let check = Node::new("check", [90.0, 380.0], "Check")
    .size(180.0, 76.0)
    .port(Port::input("in"))
    .port(Port::output("pass").label("pass"))
    .port(Port::output("fail").label("fail"));
let edge = Edge::new("check-deploy", "check", "deploy").source_port("pass");
```

Connections are pulled from outputs and land on inputs. A node with ports and no input takes
none. Make the node large enough for its ports and labels.

### Saving and loading

Turn on the `serde` feature to serialize `Node`, `Edge`, `Port` and `Viewport`:

```toml
rune-flow = { git = "https://github.com/mohamedaminetebini/rune-flow", features = ["serde"] }
```

Selection, hovering and other things the user is in the middle of are not saved.

## Controls

| Action | How |
| --- | --- |
| Pan | Drag the empty canvas, or scroll |
| Zoom | Pinch, Ctrl + wheel, or the zoom buttons |
| Connect | Hover a node and drag from a dot onto another node |
| Select several | Shift-drag a box, or Shift/Ctrl-click (Cmd on macOS) |
| Delete | Delete or Backspace |

## Limitations

- Moving and connecting nodes needs a pointer. Build your own key bindings on top if your
  app must work without one.
- No built-in undo, auto layout, grouping or nested flows.
- One edge shape (a curve).
- Every node and edge is built each frame. Very large graphs have not been tested.

## Run the example

```sh
cargo run -p basic
```

Render it to a PNG without opening a window:

```sh
cargo run -p basic -- --snap flow.png --scene controls
```

## Contributing

See [CONTRIBUTING.md](./CONTRIBUTING.md).

## License

[MIT](./LICENSE)
