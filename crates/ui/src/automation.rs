//! A window's controls as a test or an agent reads them: each one's role, name
//! and state, and the actions it takes, read from gpui's accessibility tree and
//! acted on through it. The tree holds an element only once it has an id and a
//! role; bezel's components carry both.
//!
//! The window builds the tree only after `window.request_a11y_tree(true)`, or
//! while assistive technology is connected, and a snapshot reads the last
//! frame's.

use gpui::{
    App, Bounds, Pixels, Window,
    accesskit::{Action, ActionData, ActionRequest, Node, NodeId, Role, Toggled, TreeId},
    point, px,
};
use std::{collections::HashMap, fmt};

/// What starts each line [`report`] prints.
pub const REPORT_PREFIX: &str = "bezel-automation ";

/// One control of the last frame: every node of the tree but the window's root
/// and the runs of text inside the controls.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub id: NodeId,
    pub role: Role,
    /// What a person or an agent finds it by.
    pub name: Option<String>,
    pub value: Option<String>,
    pub placeholder: Option<String>,
    pub toggled: Option<Toggled>,
    pub selected: Option<bool>,
    /// Where it lies in the window, in points.
    pub bounds: Option<Bounds<Pixels>>,
    pub actions: Vec<Action>,
    /// The nearest control it sits inside.
    pub within: Option<NodeId>,
}

impl Control {
    fn read(id: NodeId, node: &Node, within: Option<NodeId>, scale: f32) -> Self {
        Self {
            id,
            role: node.role(),
            name: node.label().map(str::to_owned),
            value: node.value().map(str::to_owned),
            placeholder: node.placeholder().map(str::to_owned),
            toggled: node.toggled(),
            selected: node.is_selected(),
            // gpui writes a node's bounds in device pixels.
            bounds: node.bounds().map(|rect| {
                let points = |value: f64| px(value as f32 / scale);
                Bounds::from_corners(
                    point(points(rect.x0), points(rect.y0)),
                    point(points(rect.x1), points(rect.y1)),
                )
            }),
            actions: (0..=u8::MAX)
                .map_while(Action::n)
                .filter(|action| node.supports_action(*action))
                .collect(),
            within,
        }
    }

    /// Whether it does something a person or an agent asks for, which is what
    /// needs a name to be asked by.
    fn acts(&self) -> bool {
        self.actions.iter().any(|action| *action != Action::Focus)
    }
}

/// The window's controls, in tree order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub controls: Vec<Control>,
}

impl Snapshot {
    /// The last frame's controls. Empty before a frame built the tree.
    pub fn of(window: &Window) -> Self {
        let Some(tree) = window.a11y_tree() else {
            return Self::default();
        };
        let nodes: HashMap<NodeId, &Node> =
            tree.nodes.iter().map(|(id, node)| (*id, node)).collect();
        let Some(root) = tree.tree.as_ref().map(|tree| tree.root) else {
            return Self::default();
        };
        let mut controls = Vec::new();
        let mut stack = vec![(root, None)];
        while let Some((id, within)) = stack.pop() {
            let Some(node) = nodes.get(&id) else { continue };
            let listed = id != root && node.role() != Role::Label;
            if listed {
                controls.push(Control::read(id, node, within, window.scale_factor()));
            }
            let within = if listed { Some(id) } else { within };
            stack.extend(node.children().iter().rev().map(|child| (*child, within)));
        }
        Self { controls }
    }

    /// Where the controls break a rule a test or an agent relies on, in tree
    /// order. Empty for a window every control of which can be found and read.
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for control in &self.controls {
            let kind = match control.role {
                _ if control.acts() && control.name.is_none() => Some(ProblemKind::Unnamed),
                Role::TabList => {
                    let tabs = self.inside(control.id).filter(|tab| tab.role == Role::Tab);
                    let (count, selected) = tabs.fold((0, 0), |(count, selected), tab| {
                        (
                            count + 1,
                            selected + usize::from(tab.selected == Some(true)),
                        )
                    });
                    match (count, selected) {
                        (0, _) => Some(ProblemKind::EmptyTabList),
                        (_, 1) => None,
                        (_, selected) => Some(ProblemKind::SelectedTabs(selected)),
                    }
                }
                Role::Tab => {
                    let list = control.within.and_then(|id| self.by_id(id));
                    (list.map(|list| list.role) != Some(Role::TabList))
                        .then_some(ProblemKind::TabOutsideList)
                }
                Role::Switch | Role::CheckBox => {
                    control.toggled.is_none().then_some(ProblemKind::Untoggled)
                }
                _ => None,
            };
            problems.extend(kind.map(|kind| Problem {
                control: control.clone(),
                kind,
            }));
        }
        problems
    }

    fn by_id(&self, id: NodeId) -> Option<&Control> {
        self.controls.iter().find(|control| control.id == id)
    }

    /// The controls whose nearest enclosing control is `id`.
    fn inside(&self, id: NodeId) -> impl Iterator<Item = &Control> {
        self.controls
            .iter()
            .filter(move |control| control.within == Some(id))
    }

    /// The one control called `name`.
    pub fn named(&self, name: &str) -> Result<&Control, Error> {
        let mut matches = self
            .controls
            .iter()
            .filter(|control| control.name.as_deref() == Some(name));
        match (matches.next(), matches.next()) {
            (Some(control), None) => Ok(control),
            (None, _) => Err(Error::Missing(name.to_owned())),
            (Some(first), Some(second)) => Err(Error::Ambiguous {
                name: name.to_owned(),
                matches: [first, second]
                    .into_iter()
                    .chain(matches)
                    .cloned()
                    .collect(),
            }),
        }
    }
}

/// A control that breaks a rule, from [`Snapshot::problems`].
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub control: Control,
    pub kind: ProblemKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    /// It takes an action and has no name to be asked for it by.
    Unnamed,
    /// A tab list holds no tab.
    EmptyTabList,
    /// A tab list has this many tabs selected, not one.
    SelectedTabs(usize),
    /// A tab sits directly inside something other than a tab list.
    TabOutsideList,
    /// A switch or a checkbox says neither on nor off.
    Untoggled,
}

/// Prints the window's state to stderr each time it changes, one line of JSON
/// after [`REPORT_PREFIX`], for a test driving the app from outside it (a
/// simulator, a device): its [`Snapshot`]'s `controls`, the number of
/// `backdrops` the last frame painted ([`crate::surface::Backdrop::painted`]),
/// the theme's `appearance`, the window's `size` in points and its effective
/// `insets` (`Window::insets`) as `[top, right, bottom, left]`. Requests the
/// window's accessibility tree; runs for as long as the window does.
pub fn report(window: &mut Window, cx: &mut App) {
    window.request_a11y_tree(true);
    window
        .spawn(cx, async move |cx| {
            let mut last = None;
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let Ok(state) = cx.update(|window, cx| {
                    let mut state = Snapshot::of(window).to_json();
                    state["backdrops"] = crate::surface::Backdrop::painted(window).len().into();
                    state["appearance"] = format!("{:?}", theme::Theme::of(cx).appearance).into();
                    let size = window.viewport_size();
                    state["size"] = [f32::from(size.width), f32::from(size.height)].into();
                    let insets = window.insets().effective();
                    state["insets"] = [
                        f32::from(insets.top),
                        f32::from(insets.right),
                        f32::from(insets.bottom),
                        f32::from(insets.left),
                    ]
                    .into();
                    state
                }) else {
                    return;
                };
                if last.as_ref() != Some(&state) {
                    eprintln!("{REPORT_PREFIX}{state}");
                    last = Some(state);
                }
            }
        })
        .detach();
}

impl Snapshot {
    /// The controls as JSON: each one's role, name, value, toggled and
    /// selected state, and bounds in points as `[x, y, width, height]`.
    pub fn to_json(&self) -> serde_json::Value {
        let controls: Vec<_> = self
            .controls
            .iter()
            .map(|control| {
                serde_json::json!({
                    "role": format!("{:?}", control.role),
                    "name": control.name,
                    "value": control.value,
                    "toggled": control.toggled.map(|toggled| format!("{toggled:?}")),
                    "selected": control.selected,
                    "bounds": control.bounds.map(|bounds| [
                        f32::from(bounds.origin.x),
                        f32::from(bounds.origin.y),
                        f32::from(bounds.size.width),
                        f32::from(bounds.size.height),
                    ]),
                })
            })
            .collect();
        serde_json::json!({ "controls": controls })
    }
}

/// Why [`act`] did nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// No control of the last frame has the name.
    Missing(String),
    /// More than one does.
    Ambiguous { name: String, matches: Vec<Control> },
    /// The control does not take the action.
    Unsupported {
        control: Box<Control>,
        action: Action,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "no control is named {name:?}"),
            Self::Ambiguous { name, matches } => {
                write!(f, "{} controls are named {name:?}:", matches.len())?;
                for control in matches {
                    write!(f, " {:?} {:?};", control.role, control.id)?;
                }
                Ok(())
            }
            Self::Unsupported { control, action } => write!(
                f,
                "{:?} {:?} takes {:?}, not {action:?}",
                control.role, control.name, control.actions
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Perform `action` on the control called `name` in the last frame, the way
/// assistive technology would: a click lands at its center, `SetValue` with
/// `ActionData::Value` replaces a text field's content.
pub fn act(
    window: &mut Window,
    cx: &mut App,
    name: &str,
    action: Action,
    data: Option<ActionData>,
) -> Result<(), Error> {
    let control = Snapshot::of(window).named(name)?.clone();
    if !control.actions.contains(&action) {
        return Err(Error::Unsupported {
            control: Box::new(control),
            action,
        });
    }
    window.perform_a11y_action(
        ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: control.id,
            data,
        },
        cx,
    );
    Ok(())
}
