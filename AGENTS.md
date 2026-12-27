# Notes for agents

- `src/roll.rs` is a roll from start to end, `src/local.rs` the same for files on
  disk, `src/apply.rs` what both do once images are chosen.
- Names in the store are `<stamp>_<output>_<category>.<ext>`. Sorting them sorts by
  age, and other programs read them too, so do not change the format.
- `history.log` has five columns split by tabs. `block` finds the source of a stored
  image there.
- Colours are compared by histogram, `reject_threshold` on the distance alone. The
  bonus for vivid images only orders what is left.
- A roll ends in `process::exit`, because open requests would keep it alive.
- Every option needs a default in `src/config.rs` and a line in
  `config.default.toml`. A test parses that file.
- Do not test against the boards in a loop. Use a throwaway `HOME`,
  `output_source = "manual"` and a stub for the setter.

Before you are done:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
