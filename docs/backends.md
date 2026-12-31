# Controller backends

[Home](../README.md) · [Controller selection](language.md#controller-selection) · [IDEC instruction index](coverage.md)

A RungC program targets one controller. The source names that controller and uses its device addresses and supported instructions. A new backend can share the language while producing a different project format.

## Supported controllers

| Source ID | Controller | Project | Final conversion |
|---|---|---|---|
| `idec.fc6a-c24p1ce` | IDEC FC6A-C24P1CE | `.pjw` | WindLDR 9.5 |

The installed compiler reports its targets with `./rungc targets`. AutomationDirect CLICK is a candidate for a future backend. No CLICK target is registered.

## Source to project

1. `src/include.rs` resolves file directives relative to their containing files. `src/rungc.rs` tokenizes the source, keeps comments and line numbers, and reads the optional controller declaration. It provides scalar type names and a shared expression parser. The backend supplies the meaning of operands and operators.
2. `src/backend.rs` selects a registered controller using the exact ID. Files without a declaration keep the IDEC default. Selection happens before instruction and device validation, so an unknown controller never reaches the IDEC parser.
3. The chosen compiler consumes the remaining tokens. It handles declarations, statements, valid instruction forms, device ranges, storage allocation and lowering. The `Program` interface supplies a listing, build bytes, a summary and optional memory map, notices and verification. The registry provides the file extension.
4. `src/main.rs` handles file I/O. `map` shows address assignments. `list` only requests a listing. `build` writes the project. `verify` asks the selected backend to check the compiled bytes. The current `inspect`, `catalog` and `coverage` commands are IDEC-specific.

For Rust callers, `rungc::backend::compile_file(path)` loads an entry file and its includes and follows the controller declaration. Use `rungc::compile_file(path)` for typed IDEC networks. The string APIs `rungc::backend::compile`, `rungc::compile` and `rungc::compile_for` accept self-contained programs and never resolve paths on disk.

## Shared behavior and controller limits

Keep the meaning of supported RungC constructs consistent. For example, an ordinary bit assignment drives a coil, `set` and `reset` change a latch, and a disabled numeric write preserves the prior value. Code can observe writes earlier in the same scan. Preserve those properties when translating branches or simplifying contacts.

The FC6A parser still handles statement syntax alongside controller checks. When adding another controller, extract common statement parsing where both implementations use it. Keep automatic address allocation, controller instruction names, timer units, register layouts, native limits and project settings in the backend. Report an unsupported construct at its source line if the controller cannot implement its semantics.

The optional `Program::simulate` method lets a controller run its compiled program against scripted inputs. The default returns an unsupported-operation error. FC6A uses the same typed networks as the ladder writer and resolves names from the allocated variables. See the [simulator guide](simulator.md).

## Adding a controller

1. Identify an exact controller model, software version and editable output format. Obtain small reference projects for that combination and establish how to verify the generated output.
2. Create a controller module with a `Backend` descriptor and add it to `TARGETS`. Keep existing IDs stable. Leave `DEFAULT` pointing to the legacy IDEC controller.
3. Start with a scan containing a series contact path, an ordinary coil and an explicit latch. Check false conditions, simultaneous set/reset requests and scan order. Reuse the RungC token stream and expression parser. A backend can use its own typed representation and writer.
4. Add controller-specific examples and tests for valid and rejected devices and calls. Keep their coverage separate from the IDEC example sweep. Test selection, listing and the artifact in the destination editor.
5. Document the supported subset and verification limits. Distinguish a successful build from editor conversion and hardware testing.

The test-only backend in `src/backend.rs` demonstrates selection and expression parsing with a different output representation. `tests/targets.rs` checks source diagnostics, compatibility and byte-for-byte IDEC project parity.
