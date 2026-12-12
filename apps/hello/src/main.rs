//! The README's example — the smallest consumer of bezel. One window, a
//! click counter, a switch that flips light/dark. Every gpui type path is
//! `bezel::gpui`, exactly as an external app would consume the library.

use bezel::{
    gpui::{
        App, AppContext as _, Bounds, Context, FocusHandle, Menu, MenuItem, Role, SharedString,
        Toggled, Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, size,
    },
    theme::{self, Appearance, TextStyle, Theme, Typeset, appearance::AppearanceMode},
    ui::{
        self, focus,
        widgets::{Button, ButtonStyle, Controls},
    },
};
use theme::AppExt as _;

actions!(hello, [Quit]);

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        // Fonts, the appearance, and every component's keys.
        if let Err(err) = ui::init(AppearanceMode::System, cx) {
            eprintln!("FONT REGISTRATION FAILED: {err:?}");
        }
        // Without a menu item `cmd-q` does nothing — a gpui app gets no
        // menu for free, the standard ones come from a nib and there is
        // no nib here.
        cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
        cx.set_menus(vec![
            Menu::new("hello").items([MenuItem::action("Quit", Quit)]),
        ]);
        let bounds = Bounds::centered(None, size(px(520.0), px(360.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Theme::of(cx).window_options()
        };
        cx.open_window(options, |window, cx| {
            theme::appearance::observe_window(window, cx).detach();
            // For a test driving hello in a simulator: see `ui::automation::report`.
            if std::env::var_os("BEZEL_AUTOMATION").is_some() {
                ui::automation::report(window, cx);
            }
            cx.new(Hello::new)
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

struct Hello {
    clicks: usize,
    toggle: FocusHandle,
}

impl Hello {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            clicks: 0,
            toggle: cx.focus_handle(),
        }
    }
}

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let dark = matches!(theme.appearance, Appearance::Dark);
        // The switch's state lives in the appearance global, not in the view —
        // flipping it repaints the whole window.
        let flip = move |cx: &mut Context<Self>| {
            cx.set_appearance_mode(if dark {
                AppearanceMode::Light
            } else {
                AppearanceMode::Dark
            });
            cx.notify();
        };
        focus::traversal(
            div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(16.0))
                .bg(theme.bg)
                .text_color(theme.text)
                .child(div().text_style(TextStyle::Title).child("hello, bezel"))
                .child(
                    Button::new("click", "Click me")
                        .button_style(ButtonStyle::Prominent)
                        .on_press(cx.listener(|view, _, _, cx| {
                            view.clicks += 1;
                            cx.notify();
                        })),
                )
                .child({
                    let clicks = SharedString::from(format!("clicked {} times", self.clicks));
                    div()
                        .id("clicks")
                        .role(Role::Status)
                        .aria_label(clicks.clone())
                        .text_style(TextStyle::Body)
                        .text_color(theme.text_muted)
                        .child(clicks)
                })
                .child(focus::pressable(
                    theme,
                    &self.toggle,
                    theme
                        .toggle(dark)
                        .id("theme")
                        .role(Role::Switch)
                        .aria_label("Dark appearance")
                        .aria_toggled(if dark { Toggled::True } else { Toggled::False })
                        .cursor_pointer(),
                    true,
                    cx.listener(move |_, _, _, cx| flip(cx)),
                )),
        )
    }
}
