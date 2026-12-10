//! [`Tooltip`] — the small hover label.
//!
//! Mount with [`TooltipExt::with_tooltip`]. Set the delay on the trigger
//! with `.tooltip_show_delay(..)`.
//!
//! ```ignore
//! use ui::tooltip::{Tooltip, TooltipExt as _};
//!
//! div()
//!     .id("copy")
//!     .with_tooltip(|window, cx| Tooltip::text("Copy path", window, cx))
//!     .child("⌘C")
//! ```

use gpui::{
    Action, AnyView, App, Context, InteractiveText, IntoElement, SharedString,
    StatefulInteractiveElement, Window, div, prelude::*, px,
};

use theme::{TextStyle, Theme, Typeset};

use crate::{floating::HoverLayer, keys, popover, surface};

pub trait TooltipExt: StatefulInteractiveElement + Sized {
    /// Mount a tooltip on this trigger. The tooltip blocks the mouse beneath it.
    #[allow(clippy::disallowed_methods)]
    fn with_tooltip(self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.tooltip(move |window, cx| {
            let content = build(window, cx);
            HoverLayer::with_view(content, cx)
        })
    }
}

impl<E: StatefulInteractiveElement> TooltipExt for E {}

pub struct Tooltip {
    text: SharedString,
    /// Optional keystroke shown right-aligned, e.g. `⌘C`.
    keystroke: Option<SharedString>,
}

impl Tooltip {
    /// Mount a tooltip for the character at the hovered byte index.
    #[allow(clippy::disallowed_methods)]
    pub fn attach_text(
        trigger: InteractiveText,
        build: impl Fn(usize, &mut Window, &mut App) -> Option<AnyView> + 'static,
    ) -> InteractiveText {
        trigger.tooltip(move |index, window, cx| {
            let content = build(index, window, cx)?;
            Some(HoverLayer::with_view(content, cx))
        })
    }

    /// A plain text tooltip.
    pub fn text(text: impl Into<SharedString>, _window: &mut Window, cx: &mut App) -> AnyView {
        let text = text.into();
        cx.new(|_| Self {
            text,
            keystroke: None,
        })
        .into()
    }

    /// A tooltip that also names the shortcut — the pairing that keeps
    /// keyboard affordances discoverable without a menu.
    pub fn with_keystroke(
        text: impl Into<SharedString>,
        keystroke: impl Into<SharedString>,
        _window: &mut Window,
        cx: &mut App,
    ) -> AnyView {
        let (text, keystroke) = (text.into(), keystroke.into());
        cx.new(|_| Self {
            text,
            keystroke: Some(keystroke),
        })
        .into()
    }

    /// The same pairing with the chord read off the keymap rather than typed
    /// in, so rebinding the action moves the hint with it. Falls back to plain
    /// text when nothing is bound.
    ///
    /// A tooltip is built on hover, while the surface it describes still holds
    /// focus, so [`keys::shortcut`] is the right lookup — use
    /// [`Tooltip::for_action_in`] where it is not, such as a button that moves
    /// focus to itself.
    pub fn for_action(
        text: impl Into<SharedString>,
        action: &dyn Action,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyView {
        let text = text.into();
        let keystroke = keys::shortcut(action, window, cx);
        cx.new(|_| Self { text, keystroke }).into()
    }

    /// [`Tooltip::for_action`] against a named key context instead of whatever
    /// holds focus.
    pub fn for_action_in(
        text: impl Into<SharedString>,
        action: &dyn Action,
        context: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyView {
        let text = text.into();
        let keystroke = keys::shortcut_in(action, context, window, cx);
        cx.new(|_| Self { text, keystroke }).into()
    }
}

impl Tooltip {
    /// The card a tooltip paints, for use inside another view.
    pub fn card(
        text: impl Into<SharedString>,
        keystroke: Option<SharedString>,
        cx: &App,
    ) -> gpui::AnyElement {
        let text = text.into();
        surface::of(
            "tooltip",
            Theme::of(cx).popover_surface,
            move |theme, _, _| {
                // Tooltips are small and frequent, so this is a tighter card than
                // `popover_card`: less padding, no menu rhythm.
                popover::popover_card(theme)
                    .px(px(8.0))
                    .py(px(5.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(Theme::SPACE))
                    .text_style(TextStyle::Callout)
                    .text_color(theme.text)
                    .child(text)
                    .when_some(keystroke, |card, keystroke| {
                        card.child(
                            div()
                                .text_style(TextStyle::Subheadline)
                                .text_color(theme.text_faint)
                                .child(keystroke),
                        )
                    })
            },
        )
        .into_any_element()
    }
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Self::card(self.text.clone(), self.keystroke.clone(), cx)
    }
}
