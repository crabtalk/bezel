---
title: Hover card
description: A preview that stays open while the pointer is inside it.
prompt: Show a profile preview with initials, bio and location when I hover an @mention.
---

```rust
use ui::hover_card::{HoverCard, HoverCardExt as _};

div()
    .id("clearloop")
    .with_hover_card(|window, cx| {
        HoverCard::person("CL", "clearloop", "Builds desktop software in Rust.", "Shanghai", window, cx)
    })
    .child("@clearloop")
```

- `HoverCard::attach_text` chooses a custom card by the hovered byte index in interactive text.
- `HoverCard::summary` is a heading and prose, without the avatar or meta line.
- The delay is gpui's: `.tooltip_show_delay(..)` on the element.
