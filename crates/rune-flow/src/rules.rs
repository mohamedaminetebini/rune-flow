//! Which connections the user may make.

use crate::{Connection, Edge};

/// Limits on connections made with the mouse. Everything is allowed by default. Edges you
/// add in code are not checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Whether a node may become a child of its own descendant. A node can never connect to
    /// itself.
    pub loops: bool,
    /// Whether a child may have more than one parent.
    pub many_parents: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { loops: true, many_parents: true }
    }
}

impl Rules {
    /// A strict tree: no loops, and one parent per child.
    pub fn tree() -> Self {
        Rules { loops: false, many_parents: false }
    }

    /// Whether `connection` may be added to `edges`. Reconnecting a pair that is already
    /// joined, to move its sides, is always allowed.
    pub fn allows(&self, connection: &Connection, edges: &[Edge]) -> bool {
        let Connection { source, target, .. } = connection;
        if source == target {
            return false;
        }
        if edges.iter().any(|e| &e.source == source && &e.target == target) {
            return true;
        }
        let has_parent = edges.iter().any(|e| &e.target == target);
        (self.many_parents || !has_parent) && (self.loops || !reaches(target, source, edges))
    }
}

/// Whether following edges from parent to child leads from `from` to `to`.
fn reaches(from: &str, to: &str, edges: &[Edge]) -> bool {
    let mut seen = vec![from];
    let mut next = 0;
    while let Some(&node) = seen.get(next) {
        next += 1;
        for edge in edges.iter().filter(|e| e.source == node) {
            if edge.target == to {
                return true;
            }
            if !seen.contains(&edge.target.as_str()) {
                seen.push(&edge.target);
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Side;

    fn connect(source: &str, target: &str) -> Connection {
        Connection {
            source: source.into(),
            source_side: Side::Right,
            target: target.into(),
            target_side: Side::Left,
            source_port: None,
            target_port: None,
        }
    }

    /// a → b → c
    fn chain() -> Vec<Edge> {
        vec![Edge::new("ab", "a", "b"), Edge::new("bc", "b", "c")]
    }

    #[test]
    fn loops_and_extra_parents_are_allowed_by_default() {
        let rules = Rules::default();
        assert!(rules.allows(&connect("c", "a"), &chain()));
        assert!(rules.allows(&connect("a", "c"), &chain()));
        assert!(!rules.allows(&connect("a", "a"), &chain()));
    }

    #[test]
    fn loops_can_be_turned_off_alone() {
        let rules = Rules { loops: false, ..Rules::default() };
        assert!(!rules.allows(&connect("c", "a"), &chain()));
        assert!(!rules.allows(&connect("b", "a"), &chain()));
        assert!(rules.allows(&connect("a", "c"), &chain()));
    }

    #[test]
    fn a_tree_gives_each_child_one_parent() {
        let rules = Rules::tree();
        assert!(!rules.allows(&connect("a", "c"), &chain()));
        assert!(rules.allows(&connect("c", "d"), &chain()));
        assert!(rules.allows(&connect("a", "b"), &chain()));
    }

    #[test]
    fn searching_an_existing_loop_ends() {
        let mut edges = chain();
        edges.push(Edge::new("ca", "c", "a"));
        assert!(!reaches("a", "z", &edges));
    }
}
