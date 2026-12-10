<!-- SOURCE: SesMotion Architecture and Dev Plan.md | EXTRACTED: Naming Contracts, Layout/Units, and Theme/Component Scope (Sections 4.6, 5, 6) | DO NOT EDIT MANUALLY — edit source and re-run init -->

# SesMotion — Naming Contracts & Style System

> Note: SesMotion is a headless engine with no GUI (Section 2). There are no UI design tokens; this file captures the engine's naming contracts, layout/unit conventions, and v1 theme/component scope.

## 6. Naming contracts (seed for NAMING.md)

- Crates are named sesmotion-*. Item types, property names, command names and preset names are lowercase snake_case.
- Item ids are snake_case and unique within a project.
- Time fields are in seconds: at (start offset), dur (duration), duration (scene length).
- Colors are #RRGGBB or #RRGGBBAA, or a theme token such as $accent.
- Error codes are E_ followed by SCREAMING_SNAKE (E_OFF_CANVAS, E_UNKNOWN_ITEM, E_TIME_OUT_OF_SCENE); warnings use W_.
- Commands: add, set, remove, move, group, animate, scene_add, theme_set, tool.
- Custom tool names are snake_case and may not reuse a built-in command, preset or component name. Manifest fields are name, description, params, example, version.
- Once frozen, a name changes only through a decision log entry that lists every place affected.

## 4.6 Layout and units

- A number means pixels on the canvas; a string like "50%" is relative to the parent box.
- Anchors: top_left, top, top_right, left, center, right, bottom_left, bottom, bottom_right.
- Text can auto-fit to a box with min and max size.
- Platform safe zones are defined per ratio and used by validation.

## 5. Scope freeze for v1 (In-scope items, properties, themes, components)

In:

- Ratios 16:9, 9:16, 1:1, 4:5; fps and resolution settings
- Items: text, rect, ellipse, line, image, svg, group
- Properties: position, size, anchor, rotation, scale, opacity, fill, linear gradient, stroke, corner radius, shadow, blur, glow
- Keyframes, easing, ten presets, text reveals (per word, per letter, typewriter, count up), stagger, relative timing
- Scenes with cut, fade and slide transitions
- Themes and four components: title_card, lower_third, stat_card, callout
