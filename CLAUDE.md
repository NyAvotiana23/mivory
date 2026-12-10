# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

@AGENTS.md

The imported `AGENTS.md` covers commands, layout, conventions, security rules and product constraints. This file adds only what Claude Code needs on top of it.

## Single tests

```bash
npx vitest run src/features/kanban/logic.test.ts     # one frontend test file
npx vitest run -t "nom du test"                      # filter by test name
cd desktop && cargo test <name_substring>            # Rust tests matching a name
cd desktop && cargo test --test <file_stem>          # one integration test file in desktop/tests/
```

Run `npm run build` once before any `cargo` command: `tauri::generate_context!` fails if `dist/` does not exist.

## Big-picture architecture

**One frontend, four windows.** `index.html` and `src/main.tsx` are shared. `main.tsx` picks the React app from the Tauri window label (`main`, `widget`, `quick-note`, `rec-banner`). Each window has its own capability file in `desktop/capabilities/`. A new window needs a label in `main.tsx`, a window definition on the Rust side (`system/windows.rs`), and its own capability.

**Startup (`desktop/src/lib.rs` `run()`).** The order matters:
1. single-instance plugin (must be first);
2. resolve `AppPaths` (`--data-dir` overrides the root);
3. apply a pending backup restore *before* the DB opens;
4. open the sqlx pool and `SettingsStore`, then put both in `AppState`;
5. spawn the scheduler, the job worker (skipped in `--safe-mode`), tray, hotkeys, capture windows and recorder crash recovery.

Closing a window hides it. The app keeps running in the tray.

**Capture to tasks flow.**
1. A hotkey (`system/hotkeys.rs`) or a command calls `audio/recorder.rs`. The recorder emits `recording://state` and writes FLAC.
2. The note row is saved, and a job is enqueued in the SQLite job queue (`jobs/queue.rs`). Then `AppState.job_notify` is notified.
3. `jobs/worker.rs` wakes on that notify, or every 30 s. It claims due jobs and runs `ai/pipeline.rs`.
4. The pipeline runs `transcribe` (STT), then `analyze` (LLM, with the prompt from `prompts/analysis.md`). It validates the JSON against `ai/schema.rs` and creates tasks.
5. Each status change emits `note://status`. Data changes emit `data://changed`.

The pipeline knows only the `SttProvider` / `LlmProvider` traits and the profiles in `ai/registry.rs` (L-08). Concrete providers live in `ai/adapters/`. An offline error reschedules the job and does not use up a retry. A non-network error falls back to the backup profile.

**Frontend sync loop.** Rust mutations call `emit_changed(app, Entity::X)` (`desktop/src/events.rs`). The frontend `useTauriEvent(EVT.dataChanged, …)` invalidates the TanStack Query keys for that `Entity` (`src/lib/queryClient.ts`). When adding a new entity, update both the Rust `Entity` enum and the TS `ENTITIES` list; the `entities_match_frontend` test fails if they differ.

**Settings.** `settings/registry.rs` declares the keys and their defaults. `SettingsStore` (`settings/store.rs`) keeps them cached in memory and stores them in SQLite. Read a value with `state.settings.get::<T>("dotted.key")`. Emit `"settings"` after a change.

**Background scheduler (`scheduler.rs`).** It runs the daily digest e-mail (with a catch-up send before noon, at most one per day), the daily backup, disk-space checks and audio integrity checks. It runs separately from the AI job worker.

## Current state

`RESTE_A_FAIRE.md` is the source of truth for what is broken or unverified. At the time of the first commit, the Rust code had **never compiled**. Expect `cargo check` errors in the audio, FLAC, zip, rustls and jsonschema code. Fix the compile errors first, before you trust any Rust test result.
