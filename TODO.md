# RungC roadmap

## Memory

- [x] [Allocate addresses](docs/language.md#automatic-addresses) for global bits, numeric values and arrays when the programmer omits a device. Respect explicit bindings and report the layout with `rungc map`.

## Numeric expressions

- [x] [Constant folding](docs/language.md#constant-folding) — Evaluate constant arithmetic using FC6A widths, overflow rules and float rounding.
- [x] [Numeric promotion](docs/language.md#numeric-promotion) — Widen compatible operands and require explicit casts for potentially lossy conversions.

## Simulation

- [x] [Native PLC simulator](docs/simulator.md) — Run repeatable FC6A scans on Linux with scripted inputs and assertions on coils, latches, edges, timers and registers.

## Editors

- [x] [Neovim and VS Code](docs/editors.md) — Shared language server, diagnostics, completion, hover, signatures, symbol navigation, rename and highlighting.

## Upcoming work

- [ ] **Tree-sitter** — Add structural editing support for RungC.
- [ ] **Standard library** — Provide reusable scaling, hysteresis, state machines and control functions with examples and tests.
