# Coding Guidelines

- Read all *.md files in the repository (including in hidden folders) before starting any task.
- When writing tests to reproduce gameplay bugs or to test attacks,
abilities or trainer cards, unless its a specific in-memory function,
try to make the tests at the Game class public API level. Similar to `test_genome_hacking_uses_copied_attack_as_mew_ex_attack`. In particular,
try to use helper functions like `get_test_game_with_board` to reduce
boilerplate.
- Bring types and functions into scope with `use` at the top of the module and
refer to them by their short name: `Arc::new(TrainerCard { .. })`, not
`std::sync::Arc::new(crate::models::TrainerCard { .. })`. This applies to
tests too. If only a nested `mod tests` needs a name, put the `use` inside
that module. Write a qualified path only to resolve a real name clash, and
then keep it as short as possible (`fmt::Result` after `use std::fmt;`).
Clippy's `absolute_paths` lint enforces this in CI.
