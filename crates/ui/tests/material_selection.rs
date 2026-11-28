use gpui::{
    Bounds, Context, Modifiers, MouseButton, Render, TestAppContext, VisualTestContext, Window,
    div, point, prelude::*, px, size,
};
use theme::{Glass, SelectionMaterial, SurfaceStyle, Theme};
use ui::{surface, tabs};

struct Controls {
    clicks: Vec<usize>,
}

impl Render for Controls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.native_surfaces.materials = true;
        let theme = Theme::of(cx);
        div().flex().children((0..2).map(|index| {
            tabs::chip(theme, tabs::State::Focused)
                .id(index)
                .w(px(100.))
                .debug_selector(move || format!("selection-{index}"))
                .child("Tab")
                .on_click(cx.listener(move |host, _, _, _| host.clicks.push(index)))
        }))
    }
}

#[gpui::test]
fn native_selections_preserve_control_geometry_and_independent_clicks(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::install_custom(
            Theme {
                glass: true,
                ..Theme::dark()
            },
            cx,
        )
    });
    let window = cx.add_window(|_, _| Controls { clicks: Vec::new() });
    let host = window.root(cx).unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(300.), px(80.)));
    visual.run_until_parked();
    for selector in ["selection-0", "selection-1"] {
        let bounds = visual.debug_bounds(selector).unwrap();
        assert_eq!(bounds.size, size(px(100.), px(Theme::BUTTON_HEIGHT)));
        visual.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::default());
        visual.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::default());
        visual.run_until_parked();
    }
    visual.update(|_, cx| assert_eq!(host.read(cx).clicks, [0, 1]));
}

#[gpui::test]
fn light_tabs_select_with_glass_on_a_native_window(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::install_custom(
            Theme {
                glass: true,
                ..Theme::light()
            },
            cx,
        )
    });
    let window = cx.add_window(|_, _| Controls { clicks: Vec::new() });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(300.), px(80.)));
    visual.run_until_parked();
    visual.update(|window, _| assert!(!window.rendered_scene().native_materials.is_empty()));
}

#[gpui::test]
fn tabs_asked_for_a_fill_paint_the_themed_selection(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::install_custom(
            Theme {
                glass: true,
                selection_material: SelectionMaterial::Fill,
                ..Theme::light()
            },
            cx,
        )
    });
    let window = cx.add_window(|_, _| Controls { clicks: Vec::new() });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(300.), px(80.)));
    visual.run_until_parked();
    visual.update(|window, cx| {
        let fill = Theme::of(cx).card_selected_bg().into();
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background == fill)
        );
        assert!(window.rendered_scene().native_materials.is_empty());
    });
}

struct Unnamed;

impl Render for Unnamed {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.native_surfaces.materials = true;
        let theme = Theme::of(cx);
        div().flex().children((0..2).map(|_| {
            tabs::chip(theme, tabs::State::Focused)
                .w(px(100.))
                .child("Tab")
        }))
    }
}

#[gpui::test]
fn selections_without_ids_paint_their_fill_rather_than_share_a_material(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::install_custom(
            Theme {
                glass: true,
                ..Theme::dark()
            },
            cx,
        )
    });
    let window = cx.add_window(|_, _| Unnamed);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(300.), px(80.)));
    visual.run_until_parked();
    visual.update(|window, cx| {
        let fill = Theme::of(cx).card_selected_bg().into();
        assert!(
            window
                .painted_quads()
                .iter()
                .any(|quad| quad.background == fill)
        );
        assert!(window.rendered_scene().native_materials.is_empty());
    });
}

struct Headless;

impl Render for Headless {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.native_surfaces.materials = false;
        let theme = Theme::of(cx);
        div()
            .flex()
            .child(surface::of(
                "headless-glass",
                SurfaceStyle::Glass(Glass::Regular),
                |_, _, _| div().w(px(100.)).h(px(40.)).rounded(px(12.)),
            ))
            .child(
                tabs::chip(theme, tabs::State::Focused)
                    .id("headless-tab")
                    .w(px(100.))
                    .child("Tab"),
            )
    }
}

#[gpui::test]
fn glass_without_native_materials_is_the_renderers(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::install_custom(
            Theme {
                glass: true,
                ..Theme::light()
            },
            cx,
        )
    });
    let window = cx.add_window(|_, _| Headless);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(300.), px(80.)));
    visual.run_until_parked();
    visual.update(|window, _| {
        // Where the renderer draws no glass, both surfaces are an opaque fill.
        let glasses = if theme::LENSED { 2 } else { 0 };
        let scene = window.rendered_scene();
        assert!(scene.native_materials.is_empty());
        assert_eq!(scene.backdrop_blurs.len(), glasses);
        let painted = surface::Backdrop::painted(window);
        assert_eq!(painted.len(), glasses);
        assert!(painted.iter().all(|backdrop| {
            backdrop.kind == surface::BackdropKind::Renderer { lens: true } && backdrop.id.is_none()
        }));
    });
}

struct Clipped;

impl Render for Clipped {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.native_surfaces.materials = true;
        let theme = Theme::of(cx);
        div().p(px(20.)).child(
            div()
                .w(px(80.))
                .overflow_hidden()
                .debug_selector(|| "clip".into())
                .child(
                    tabs::chip(theme, tabs::State::Focused)
                        .id("clipped-tab")
                        .w(px(80.))
                        .debug_selector(|| "tab".into())
                        .child("Tab"),
                ),
        )
    }
}

#[gpui::test]
fn painted_backdrops_report_each_box_and_the_clip_it_painted_under(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::install_custom(
            Theme {
                glass: true,
                ..Theme::dark()
            },
            cx,
        )
    });
    let window = cx.add_window(|_, _| Clipped);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(300.), px(80.)));
    visual.run_until_parked();
    let tab = visual.debug_bounds("tab").unwrap();
    let clip = visual.debug_bounds("clip").unwrap();
    visual.update(|window, _| {
        let painted = surface::Backdrop::painted(window);
        assert_eq!(painted.len(), 1);
        let backdrop = &painted[0];
        assert!(matches!(backdrop.kind, surface::BackdropKind::Native(_)));
        assert!(backdrop.id.is_some());
        assert_eq!(backdrop.bounds, tab);
        assert_eq!(backdrop.clip, clip);
    });
}

struct MovingSelection {
    clipped: bool,
}

impl Render for MovingSelection {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.native_surfaces.materials = true;
        let selection = surface::selection(
            "moving-selection",
            div().w(px(200.)).h(px(30.)).bg(gpui::rgb(0x123456)),
            |bounds, _, _| {
                Some((
                    Bounds::new(
                        bounds.origin + point(px(80.), px(0.)),
                        size(px(60.), px(30.)),
                    ),
                    px(15.),
                ))
            },
        );
        div()
            .w(px(180.))
            .h(px(40.))
            .when(self.clipped, |view| view.overflow_hidden())
            .child(selection)
    }
}

#[gpui::test]
fn moving_material_keeps_the_foreground_viewport(cx: &mut TestAppContext) {
    cx.update(|cx| {
        Theme::install_custom(
            Theme {
                glass: true,
                ..Theme::dark()
            },
            cx,
        )
    });
    for clipped in [false, true] {
        let window = cx.add_window(|_, _| MovingSelection { clipped });
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.simulate_resize(size(px(300.), px(80.)));
        visual.run_until_parked();
        visual.update(|window, _| {
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            let foreground = quads
                .iter()
                .find(|quad| quad.bounds.size.width.0 == 200. * scale)
                .unwrap();
            let foreground_width = if clipped { 180. } else { 200. };
            assert_eq!(
                foreground.content_mask.bounds.size.width.0,
                foreground_width * scale
            );
            assert_eq!(foreground.content_mask.bounds.size.height.0, 30. * scale);
            let scene = window.rendered_scene();
            assert_eq!(scene.native_materials.len(), 1);
            let material = &scene.native_materials[0];
            let mask_size = if clipped { (180., 40.) } else { (300., 80.) };
            assert_eq!(
                material.content_mask.bounds.size.width.0,
                mask_size.0 * scale
            );
            assert_eq!(
                material.content_mask.bounds.size.height.0,
                mask_size.1 * scale
            );
            assert!(
                foreground.order > material.end_order,
                "the moving highlight must not own the wider foreground"
            );
        });
    }
}
