---
title: Automation
description: Read a window's controls by role, name and state, and act on them by name — what a test or an agent uses instead of screenshots and clicks.
prompt: Write a test that renames the project through its field and checks the Members tab is selected after a click.
---

```rust
use gpui::{AccessibleAction, accesskit::ActionData};
use ui::automation::{self, Snapshot};

window.request_a11y_tree(true);
// … after a frame:
let snapshot = Snapshot::of(window);
assert_eq!(snapshot.named("Members")?.selected, Some(false));

automation::act(window, cx, "Members", AccessibleAction::Click, None)?;
automation::act(
    window,
    cx,
    "Project name",
    AccessibleAction::SetValue,
    Some(ActionData::Value("Atlas".into())),
)?;
```

- The window builds its accessibility tree only after
  `window.request_a11y_tree(true)`, or while assistive technology is
  connected. A snapshot reads the last frame's tree, so it lags a change by one
  frame.
- A control is in the tree once it has an element id and a role. `Button`,
  `tabs::tab`, `tabs::bar` and `TextField` carry both; `TextField::with_label`
  names a field whose visible label sits beside it.
- `theme.toggle(..)` and `theme.checkbox(..)` paint a box inside a row the
  caller owns: give that row `.role(Role::Switch)` or `.role(Role::CheckBox)`,
  `.aria_toggled(..)` and `.aria_label(..)`.
- `act` finds a control by its exact name. A name no control has, a name more
  than one has, and an action the control does not take are errors that act on
  nothing.
- `snapshot.problems()` lists the controls a test or an agent cannot rely on: one
  that takes an action and has no name, a tab list with no tab or not exactly
  one selected, a tab outside a tab list, a switch or checkbox with no toggled
  state. `assert_eq!(snapshot.problems(), Vec::new())` in a view's test keeps
  it findable.
- An element without a role is not in the tree, and no check sees it: a
  clickable `div` with no role is invisible to `act` and to `problems`.
- A click lands at the control's center, as a pointer's would, so a control
  under another one is not clicked. `SetValue` replaces a field's content
  through `TextField::set_content`, which emits `FieldEvent::Changed`.
