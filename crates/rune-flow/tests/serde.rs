#![cfg(feature = "serde")]

use rune_flow::{Edge, Node, Port, Side, Viewport};

#[test]
fn a_flow_survives_saving_and_loading() {
    let node = Node::new("a", [1.0, 2.0], "A").kind("task").port(Port::output("pass").label("ok"));
    let edge = Edge::new("e", "a", "b").sides(Side::Bottom, Side::Top).source_port("pass");
    let viewport = Viewport::new([3.0, 4.0], 2.0);
    let saved = serde_json::to_string(&(&node, &edge, viewport)).unwrap();
    let loaded: (Node, Edge, Viewport) = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, (node, edge, viewport));
}

#[test]
fn what_the_user_is_doing_is_not_saved() {
    let mut node = Node::new("a", [0.0, 0.0], "A");
    node.selected = true;
    node.hovered = true;
    node.dragging = true;
    let saved = serde_json::to_string(&node).unwrap();
    let loaded: Node = serde_json::from_str(&saved).unwrap();
    assert!(!loaded.selected && !loaded.hovered && !loaded.dragging);
}

#[test]
fn only_what_cannot_be_guessed_is_required() {
    let node: Node = serde_json::from_str(r#"{"id":"a","position":[0,0]}"#).unwrap();
    assert_eq!(node, Node::new("a", [0.0, 0.0], ""));
    let edge: Edge = serde_json::from_str(r#"{"id":"e","source":"a","target":"b"}"#).unwrap();
    assert_eq!(edge, Edge::new("e", "a", "b"));
}
