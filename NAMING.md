# NAMING.md — SesMotion Naming Contracts

Source: `docs/SesMotion Architecture and Dev Plan.md` (Section 6).

- Crates are named `sesmotion-*`. Item types, property names, command names and preset names are lowercase `snake_case`.
- Item ids are `snake_case` and unique within a project.
- Time fields are in seconds: `at` (start offset), `dur` (duration), `duration` (scene length).
- Colors are `#RRGGBB` or `#RRGGBBAA`, or a theme token such as `$accent`.
- Error codes are `E_` followed by `SCREAMING_SNAKE` (`E_OFF_CANVAS`, `E_UNKNOWN_ITEM`, `E_TIME_OUT_OF_SCENE`); warnings use `W_`.
- Commands: `add`, `set`, `remove`, `move`, `group`, `animate`, `scene_add`, `theme_set`, `tool`.
- Custom tool names are `snake_case` and may not reuse a built-in command, preset or component name. Manifest fields are `name`, `description`, `params`, `example`, `version`.
- Once frozen, a name changes only through a decision log entry that lists every place affected.
