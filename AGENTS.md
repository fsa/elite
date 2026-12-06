# AI Agent Instructions

The project currently consists of native code and a Z80 emulator. Native code takes priority but may send commands to the emulator and use its data in certain modes.

Never access emulator data directly. All emulator interaction and data access must go through the game state layer or other abstractions. The emulator will eventually be removed entirely.

## Core Principles

- Preserve Elite's original game logic unless explicitly instructed otherwise.
- Reuse original game data and algorithms whenever possible.
- Verify original behavior before treating unusual features as accidental.
- Keep game logic separate from rendering.
- Avoid unnecessary dependencies and architectural complexity.
- Avoid large files. Split code, documentation, and tests into logically organized files.
- Do not use ALL CAPS for new messages. Use Title Case as in the original game. When publishing a message, preserve its specified capitalization.

## Documentation

Before modifying a subsystem, read its relevant documentation:

- `docs/architecture/overview.md` — overall architecture.
- `docs/architecture/rendering.md` — 3D rendering.
- `docs/architecture/splash-screen.md` — splash screen.
- `docs/architecture/ship-data.md` — ship geometry and data extraction.
- `docs/architecture/game-integration.md` — Z80 integration and screen switching (index; details in `docs/architecture/game-integration/`).

Read only documentation relevant to the task.

- `docs/architecture/` documents the current project. Update relevant documents when architecture, algorithms, or significant behavior changes.
- `docs/z80/` documents the original game's architecture, based on public documentation and Z80 code analysis. Propose corrections when discrepancies are found.
- Document important design decisions and their rationale, especially when alternatives could change original game behavior.
- Do not include temporary plans, unverified assumptions, or routine change history in architecture documentation. Use a separate CHANGELOG for release history, if maintained.

## Original Game Code

The `kladov/` directory contains an AI-generated, commented Z80 assembly analysis of the original game code from `kladov.snapshot`.

Use it as the primary source for understanding original game behavior. Consult the snapshot's raw machine code only when behavior is unclear or suspicious.

Changes to `kladov/` are allowed, but always notify the human about any modifications and explain what was changed and why.

## Tests

- Tests are located in `tests/`.
- Avoid reading tests unless necessary.
- Do not modify existing tests unless required by the task.
- Prefer integration tests over inline unit tests.
- Run `cargo test` to verify changes.
