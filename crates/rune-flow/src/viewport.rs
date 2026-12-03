//! The viewport: which part of the flow is on screen, and how large.

use crate::Node;

/// The furthest the view zooms out.
pub const MIN_ZOOM: f32 = 0.25;
/// The furthest the view zooms in.
pub const MAX_ZOOM: f32 = 4.0;
/// Space left around the flow when fitting it, in canvas points.
const FIT_PADDING: f32 = 40.0;

/// Maps flow coordinates to the canvas: `screen = offset + zoom * flow`. Keep it in your
/// app's state.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Viewport {
    /// Where the flow's origin is, in points from the canvas's top-left.
    pub offset: [f32; 2],
    /// The scale: 1 is actual size.
    pub zoom: f32,
    /// The canvas's width and height, once it has been laid out; zero before that.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub size: [f32; 2],
    /// The selection box being drawn, as two opposite corners in canvas points.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub selecting: Option<[[f32; 2]; 2]>,
    /// The offset when the user grabbed the empty canvas, while they hold it.
    #[cfg_attr(feature = "serde", serde(skip))]
    grab: Option<[f32; 2]>,
}

/// Something the user did to the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewportChange {
    /// The empty canvas was pressed.
    Grab,
    /// The pointer is now `travel` points from where it grabbed the canvas.
    DragTo {
        /// Distance from the press, in canvas points.
        travel: [f32; 2],
    },
    /// The canvas was let go.
    Release,
    /// A scroll moving the content `by` points.
    Scroll {
        /// Distance in canvas points.
        by: [f32; 2],
    },
    /// Zoom by `factor`, keeping the canvas point `at` still.
    Zoom {
        /// The canvas point that stays still.
        at: [f32; 2],
        /// What the zoom is multiplied by.
        factor: f32,
    },
    /// The canvas was laid out at this width and height.
    Resized {
        /// Width and height in points.
        size: [f32; 2],
    },
    /// Put the flow point `at` in the middle of the canvas.
    CenterOn {
        /// A point in flow coordinates.
        at: [f32; 2],
    },
    /// The selection box changed, or (`None`) was let go.
    Selecting {
        /// Two opposite corners in canvas points.
        corners: Option<[[f32; 2]; 2]>,
    },
    /// Show the flow rectangle from `min` to `max`, centred.
    Fit {
        /// The rectangle's top-left, in flow coordinates.
        min: [f32; 2],
        /// Its bottom-right.
        max: [f32; 2],
    },
}

impl Default for Viewport {
    fn default() -> Self {
        Viewport::new([0.0, 0.0], 1.0)
    }
}

impl Viewport {
    /// A view at `offset`, with `zoom` kept within [`MIN_ZOOM`] and [`MAX_ZOOM`].
    pub fn new(offset: [f32; 2], zoom: f32) -> Self {
        Viewport {
            offset,
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
            size: [0.0, 0.0],
            selecting: None,
            grab: None,
        }
    }

    /// The change that shows every node, or `None` with no nodes. For your own "fit" button
    /// or shortcut: `viewport.apply(change)`.
    pub fn fit(nodes: &[Node]) -> Option<ViewportChange> {
        let first = nodes.first()?;
        let (mut min, mut max) = (first.position, first.position);
        for node in nodes {
            for i in 0..2 {
                min[i] = min[i].min(node.position[i]);
                max[i] = max[i].max(node.position[i] + node.size[i]);
            }
        }
        Some(ViewportChange::Fit { min, max })
    }

    /// Whether the user is holding the empty canvas.
    pub fn dragging(&self) -> bool {
        self.grab.is_some()
    }

    /// A flow point as a canvas point.
    pub fn to_screen(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.offset[0] + self.zoom * x, self.offset[1] + self.zoom * y]
    }

    /// Applies a change to the view.
    pub fn apply(&mut self, change: ViewportChange) {
        let [x, y] = self.offset;
        match change {
            ViewportChange::Grab => self.grab = Some(self.offset),
            ViewportChange::DragTo { travel } => {
                if let Some([gx, gy]) = self.grab {
                    self.offset = [gx + travel[0], gy + travel[1]];
                }
            }
            ViewportChange::Release => self.grab = None,
            ViewportChange::Scroll { by } => self.offset = [x + by[0], y + by[1]],
            ViewportChange::Zoom { at, factor } => {
                let zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
                let ratio = zoom / self.zoom;
                self.offset = [at[0] - (at[0] - x) * ratio, at[1] - (at[1] - y) * ratio];
                self.zoom = zoom;
            }
            ViewportChange::Resized { size } => self.size = size,
            ViewportChange::CenterOn { at } => {
                self.offset = [0, 1].map(|i| self.size[i] / 2.0 - at[i] * self.zoom);
            }
            ViewportChange::Selecting { corners } => self.selecting = corners,
            ViewportChange::Fit { min, max } => {
                if self.size[0] <= 0.0 || self.size[1] <= 0.0 {
                    return;
                }
                let scale = |i: usize| {
                    let room = (self.size[i] - 2.0 * FIT_PADDING).max(1.0);
                    room / (max[i] - min[i]).max(1.0)
                };
                self.zoom = scale(0).min(scale(1)).clamp(MIN_ZOOM, 1.0);
                self.offset =
                    [0, 1].map(|i| self.size[i] / 2.0 - (min[i] + max[i]) / 2.0 * self.zoom);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_the_point_under_the_pointer_still() {
        let mut v = Viewport::new([10.0, 20.0], 1.0);
        v.apply(ViewportChange::Zoom { at: [100.0, 100.0], factor: 2.0 });
        assert_eq!(v.zoom, 2.0);
        assert_eq!(v.to_screen([90.0, 80.0]), [100.0, 100.0]);
    }

    #[test]
    fn fit_centres_every_node_with_padding() {
        let nodes = [
            Node::new("a", [0.0, 0.0], "A").size(100.0, 50.0),
            Node::new("b", [900.0, 350.0], "B").size(100.0, 50.0),
        ];
        let mut v = Viewport::default();
        v.apply(ViewportChange::Resized { size: [580.0, 480.0] });
        v.apply(Viewport::fit(&nodes).unwrap());
        assert_eq!(v.zoom, 0.5);
        assert_eq!(v.to_screen([0.0, 0.0]), [40.0, 140.0]);
        assert_eq!(v.to_screen([1000.0, 400.0]), [540.0, 340.0]);
    }

    #[test]
    fn fit_does_not_enlarge_and_waits_for_a_size() {
        let nodes = [Node::new("a", [0.0, 0.0], "A").size(100.0, 50.0)];
        let mut v = Viewport::default();
        v.apply(Viewport::fit(&nodes).unwrap());
        assert_eq!(v, Viewport::default());
        v.apply(ViewportChange::Resized { size: [400.0, 300.0] });
        v.apply(Viewport::fit(&nodes).unwrap());
        assert_eq!((v.zoom, v.offset), (1.0, [150.0, 125.0]));
        assert_eq!(Viewport::fit(&[]), None);
    }

    #[test]
    fn zoom_stops_at_its_limits_without_drifting() {
        let mut v = Viewport::new([0.0, 0.0], MAX_ZOOM);
        v.apply(ViewportChange::Zoom { at: [100.0, 100.0], factor: 2.0 });
        assert_eq!(v, Viewport::new([0.0, 0.0], MAX_ZOOM));
    }
}
