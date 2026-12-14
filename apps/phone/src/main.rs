//! What bezel does on a phone, on one screen, for the simulator suite in
//! `tests/simulator.rs`: a split that collapses in a compact window, a list
//! pane with a button, a switch and a menu that opens on a long press, and a
//! detail pane on glass that tries to browse. Every control is named, and
//! `BEZEL_AUTOMATION` makes the app print what it shows
//! (`ui::automation::report`).

use bezel::{
    gpui::{
        AnyElement, App, AppContext as _, Context, Entity, Pixels, Point, Role, SharedString,
        Toggled, Window, div, prelude::*, px,
    },
    theme::{self, AppExt as _, Glass, SurfaceStyle, Theme, appearance::AppearanceMode},
    ui::{
        self,
        context_menu::{ContextMenu, Place, SecondaryPress as _},
        menu::Item,
        split::{Pane, Split},
        stack, surface,
        widgets::{Button, Controls as _},
        window as ui_window,
    },
};
use browser::WebView;

/// What the menu offers.
const EDITS: [&str; 3] = ["Cut", "Copy", "Paste"];

struct Phone {
    shown: Pane,
    clicks: usize,
    /// The last edit chosen off the menu.
    chose: Option<&'static str>,
    menu: ContextMenu<Self>,
    web: Entity<WebView>,
}

impl Phone {
    fn status(id: &'static str, text: SharedString) -> impl IntoElement {
        div()
            .id(id)
            .role(Role::Status)
            .aria_label(text.clone())
            .child(text)
    }

    fn list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::of(cx).clone();
        let dark = theme.appearance == theme::Appearance::Dark;
        stack::column()
            .p(px(Theme::CONTENT_MARGIN))
            .text_color(theme.text)
            .child(
                Button::new("open-detail", "Open detail").on_press(cx.listener(
                    |this, _, _, cx| {
                        this.shown = Pane::Second;
                        cx.notify();
                    },
                )),
            )
            .child(
                Button::new("count", "Count").on_press(cx.listener(|this, _, _, cx| {
                    this.clicks += 1;
                    cx.notify();
                })),
            )
            .child(Self::status(
                "clicks",
                format!("clicked {} times", self.clicks).into(),
            ))
            .child(
                theme
                    .toggle(dark)
                    .id("dark")
                    .role(Role::Switch)
                    .aria_label("Dark appearance")
                    .aria_toggled(if dark { Toggled::True } else { Toggled::False })
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.set_appearance_mode(if dark {
                            AppearanceMode::Light
                        } else {
                            AppearanceMode::Dark
                        });
                    })),
            )
            .child(
                div()
                    .id("menu-target")
                    .role(Role::Button)
                    .aria_label("Menu target")
                    .h(px(64.))
                    .rounded(px(Theme::button_radius()))
                    .bg(theme.element_hover)
                    .on_secondary_press(cx.listener(
                        |this, position: &Point<Pixels>, window, cx| {
                            this.menu.open(
                                (),
                                Place::At(*position),
                                EDITS.map(Item::action).to_vec(),
                                |this, path, _, cx| {
                                    this.chose = path.first().map(|&at| EDITS[at]);
                                    cx.notify();
                                },
                                window,
                                cx,
                            );
                        },
                    ))
                    .child("Long press for the menu"),
            )
            .child(Self::status(
                "chose",
                format!("chose {}", self.chose.unwrap_or("nothing")).into(),
            ))
            .into_any_element()
    }

    fn detail(&self, cx: &App) -> AnyElement {
        let theme = Theme::of(cx);
        let browser = match &self.web.read(cx).error {
            Some(error) => format!("browser: {error}"),
            None => "browser: loading".to_owned(),
        };
        stack::column()
            .p(px(Theme::CONTENT_MARGIN))
            .text_color(theme.text)
            .child(Self::status("detail", "Detail pane".into()))
            .child(surface::of(
                "detail-glass",
                SurfaceStyle::Glass(Glass::Regular),
                |theme, _, _| {
                    div()
                        .h(px(120.))
                        .rounded(px(Theme::surface_radius()))
                        .p(px(16.))
                        .text_color(theme.text)
                        .child("On glass")
                },
            ))
            .child(Self::status("browser", browser.into()))
            .into_any_element()
    }
}

impl Render for Phone {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.list(cx);
        let detail = self.detail(cx);
        ui_window::safe_area(
            Split::horizontal("phone", list, detail)
                .compact(self.shown)
                .on_back(cx.listener(|this, _, _, cx| {
                    this.shown = Pane::First;
                    cx.notify();
                })),
            window,
        )
        .bg(Theme::of(cx).window_bg())
        .children(
            self.menu
                .render("phone-menu", |this| &mut this.menu, window, cx),
        )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        if let Err(err) = ui::init(AppearanceMode::Light, cx) {
            eprintln!("FONT REGISTRATION FAILED: {err:?}");
        }
        cx.open_window(Theme::of(cx).window_options(), |window, cx| {
            theme::appearance::observe_window(window, cx).detach();
            if std::env::var_os("BEZEL_AUTOMATION").is_some() {
                ui::automation::report(window, cx);
            }
            let web = cx.new(|cx| WebView::new("https://example.com", window, cx));
            cx.new(|cx| {
                cx.observe(&web, |_, _, cx| cx.notify()).detach();
                Phone {
                    shown: Pane::First,
                    clicks: 0,
                    chose: None,
                    menu: ContextMenu::default(),
                    web,
                }
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
