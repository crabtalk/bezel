use crate::view::*;
use theme::{Metrics, TextStyle, Typeset as _};

/// The narrowest a name being typed is, in screen pixels at full size.
const FIELD_LEAST: f32 = 160.0;

impl CanvasView {
    /// How large a name paints against its full size: whole down to the zoom
    /// where a screen pixel spans `Style::name_most` canvas units, and
    /// shrinking with the canvas below it.
    pub(super) fn name_scale(&self) -> f32 {
        (self.editor.zoom() * self.style.name_most).min(1.0)
    }

    /// The names of named kinds' nodes, above them, and the one being typed.
    /// A name is left out where another node, not one holding its own, covers
    /// where it would sit.
    pub(super) fn names(&self, theme: &Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (z, pan) = (self.editor.zoom(), self.editor.pan());
        let scale = self.name_scale();
        let line = Metrics::from(TextStyle::Callout)
            .scaled(scale)
            .line_height();
        let gap = self.style.name_gap * scale;
        let canvas = self.editor.painted();
        let kinds = self.editor.kinds();
        let viewport = self.viewport.get();
        let at = |node: &Node| {
            Rect::of(
                node,
                self.shown
                    .get(&node.id)
                    .copied()
                    .unwrap_or((node.x as f32, node.y as f32)),
            )
        };
        canvas
            .nodes
            .iter()
            .filter_map(|node| Some((node, kinds.get(&node.kind).name.as_ref()?)))
            .filter_map(|(node, name)| {
                let typing = self
                    .editing
                    .as_ref()
                    .filter(|session| session.name_id() == Some(node.id.as_str()));
                let label = name(node).filter(|label| !label.is_empty());
                if typing.is_none() && label.is_none() {
                    return None;
                }
                let body = at(node);
                let slot = Rect {
                    x: body.x,
                    y: body.y - (line + gap) / z,
                    w: body.w,
                    h: (line + gap) / z,
                };
                let (x, y, w) = (pan.x + slot.x * z, pan.y + slot.y * z, body.w * z);
                if typing.is_none() {
                    let outside = viewport.is_some_and(|viewport| {
                        x > viewport.size.width.as_f32()
                            || y > viewport.size.height.as_f32()
                            || x + w < 0.
                            || y + line < 0.
                    });
                    let covered = canvas.nodes.iter().any(|other| {
                        let other_at = at(other);
                        other.id != node.id && other_at.meets(slot) && !other_at.holds(body)
                    });
                    if outside || covered {
                        return None;
                    }
                }
                let content = match typing {
                    Some(session) => div()
                        .w(px(w.max(FIELD_LEAST * scale)))
                        .children(session.input.inline())
                        .into_any_element(),
                    None => {
                        let (id, renamed) = (node.id.clone(), node.id.clone());
                        div()
                            .id(ElementId::Name(format!("canvas-name-{}", node.id).into()))
                            .w(px(w))
                            .text_style_at(TextStyle::Callout, scale)
                            .text_color(theme.text_muted)
                            .truncate()
                            .child(label.unwrap_or_default())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    cx.stop_propagation();
                                    if event.click_count == 2 {
                                        this.edit_name(renamed.clone(), window, cx);
                                    } else {
                                        this.press(event, Hit::Node(id.clone()), window, cx);
                                    }
                                }),
                            )
                            .into_any_element()
                    }
                };
                Some(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .h(px(line))
                        .flex()
                        .items_center()
                        .child(content)
                        .into_any_element(),
                )
            })
            .collect()
    }
}
