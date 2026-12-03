//! The zoom in, zoom out and fit buttons in the canvas's bottom-left corner.

use rune::{El, LineCap, Shape, canvas, col, el};

use crate::{FlowChange, Node, OnChange, Theme, Viewport, ViewportChange};

const BUTTON: f32 = 28.0;
const GAP: f32 = 4.0;
const MARGIN: f32 = 12.0;
/// How much one press of a zoom button zooms.
const STEP: f32 = 1.2;

pub(crate) fn controls<S: 'static>(
    nodes: &[Node],
    viewport: Viewport,
    theme: Theme,
    on_change: OnChange<S>,
) -> El {
    let center = [viewport.size[0] / 2.0, viewport.size[1] / 2.0];
    let zoom = |factor| Some(ViewportChange::Zoom { at: center, factor });
    // Icons are drawn, so they don't depend on a font having the symbols.
    let line = |shape: Shape, a, b| shape.line(a, b, 1.5, LineCap::Round, theme.text);
    let minus = line(Shape::new(), [8.0, 14.0], [20.0, 14.0]);
    let plus = line(minus.clone(), [14.0, 8.0], [14.0, 20.0]);
    // Four corners of a frame.
    let corners = [[8.0, 8.0], [20.0, 8.0], [20.0, 20.0], [8.0, 20.0]];
    let fit = corners.iter().fold(Shape::new(), |shape, &[x, y]| {
        let toward = |v: f32| if v < 14.0 { v + 4.0 } else { v - 4.0 };
        line(line(shape, [x, y], [toward(x), y]), [x, y], [x, toward(y)])
    });
    let buttons = [
        ("flow-zoom-in", "Zoom in", plus, zoom(STEP)),
        ("flow-zoom-out", "Zoom out", minus, zoom(1.0 / STEP)),
        ("flow-fit", "Fit view", fit, Viewport::fit(nodes)),
    ];
    let height = 3.0 * BUTTON + 2.0 * GAP;
    col().absolute(MARGIN, viewport.size[1] - MARGIN - height).gap(GAP).children(buttons.map(
        |(key, label, icon, change)| {
            let on_change = on_change.clone();
            el().key(key)
                .role("button")
                .label(label)
                .focusable(true)
                .size(BUTTON, BUTTON)
                .radius(6.0)
                .fill(theme.node)
                .border(1.0, theme.node_border)
                .on_press(move |state: &mut S| {
                    if let Some(change) = change {
                        on_change(state, FlowChange::Viewport(change));
                    }
                })
                .child(canvas(icon).absolute(0.0, 0.0).size(BUTTON, BUTTON))
        },
    ))
}
