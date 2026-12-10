# AGENTS.md

Guidance for AI coding agents working in this repository.

## Project

**ai-note**: a Windows desktop app (Tauri 2 + React 19). It captures a voice or text note in one keystroke, transcribes it (STT), analyzes it with an LLM, and creates tasks automatically. It also has projects, a kanban board, a planning calendar, a daily e-mail digest, an audio library, and backups.

- Spec: `PRD.md` (v0.4). Requirement IDs (`F-CAP-05`, `L-07`, `D15`…) come from it. Cite them in comments when code implements one.
- Status and open work: `RESTE_A_FAIRE.md`. Read it before starting. **The Rust backend has never been compiled or tested** (MSVC Build Tools incomplete on the dev machine). Frontend type checks, builds, and passes its tests.
- User docs: `README.md` (data locations, Gmail setup, release process).
- Docs, comments, and UI default language are **French**. Keep new comments and docs in French to match. UI strings go through i18n (FR + EN).

## Commands

```bash
npm install
npm run tauri dev            # run the app (Vite on port 1420, strict)
npm run build                # tsc --noEmit + vite build (required before cargo: generate_context! needs ../dist)
npx vitest run               # frontend tests
cd desktop && cargo check --all-targets
cd desktop && cargo test
cd desktop && cargo run --bin llm-bench -- --profiles …   # LLM benchmark on tests/fixtures/bench/notes.jsonl
npm run tauri build          # NSIS per-user installer
```

CI (`.github/workflows/ci.yml`, windows-latest): `tsc`, `vitest`, `npm run build`, `cargo test`, plus gitleaks and `cargo deny check licenses`. Run the same locally before you call a change done.

App launch flags: `--minimized`, `--no-widget`, `--data-dir <path>`, `--log-level <level>`, `--safe-mode`.

## Layout

```
src/                         React frontend
  windows/                   one entry per Tauri window: main, widget, quick-note, rec-banner
  features/<domain>/         feature modules (notes, tasks, kanban, planning, projects, search, digest, settings, onboarding, audio-library, dashboard)
  components/ui/             shared primitives (Button, Dialog, Toast…), re-exported from index.ts
  lib/api.ts                 typed wrappers for every Tauri command (hand-written, no tauri-specta)
  lib/events.ts              event names (EVT) and useTauriEvent
  lib/queryClient.ts         TanStack Query client and Entity type
  i18n/{fr,en}.json          translations, single "translation" namespace
desktop/                     Rust crate (Cargo requires the inner src/)
  src/<domain>/mod.rs        business logic and SQL; one folder per domain, same names as src/features/
  src/<domain>/commands.rs   #[tauri::command] layer, registered in lib.rs generate_handler!
                             domains: notes, tasks, projects, kanban, digest, audio_library, backup
  src/events.rs              Entity enum + emit_changed (data://changed contract with queryClient.ts)
  src/mcp.rs                 local MCP server; calls the domain commands
  src/ai/                    provider adapters, registry, chunking, JSON schema, pipeline.rs (STT → LLM → tasks), commands.rs
  src/audio/                 cpal capture, resampling, FLAC encode; commands.rs = capture + widget commands
  src/jobs/                  persistent job queue + worker (retries 30 s / 2 min / 8 min)
  src/system/                hotkeys (RegisterHotKey), tray, windows, autostart, native file dialog
  src/settings/              settings registry, store, flags, commands.rs
  src/mail/                  digest HTML render + SMTP (lettre)
  src/db/, migrations/       sqlx SQLite pool, SQL migrations (0001_init.sql)
  prompts/                   LLM prompts (analysis.md)
  capabilities/              per-window Tauri permissions (main = all, others minimal)
  tests/                     integration tests and fixtures
```

## Conventions

**Rust**
- Commands: `#[tauri::command(rename_all = "snake_case")]`, return `AppResult<T>` (`src/error.rs`). Keep them thin: call the domain's `mod.rs` logic, then `emit_changed(&app, Entity::X)` (`src/events.rs`) after each mutation.
- New domain: `desktop/src/<domain>/{mod.rs,commands.rs}`, `pub mod <domain>;` in lib.rs, matching `src/features/<domain>/` on the frontend.
- Errors: use `AppError::invalid(..)` / `AppError::not_found(..)`. Errors serialize to a string for the frontend.
- Shared state: `State<'_, AppState>` (`state.db`, `state.settings`).
- New command: add it to `generate_handler!` in `lib.rs`, add a wrapper in `src/lib/api.ts`, and update the TS types by hand. Rust and TS types drift silently, so check both sides.
- Schema change: add a new numbered file in `migrations/`. Never edit an applied migration.

**Frontend**
- Call the backend only through `api.*` from `src/lib/api.ts`. Arguments are snake_case.
- Data: TanStack Query. Invalidation is driven by the `data://changed` event, keyed by `Entity`. Do not poll.
- Events: use `EVT` constants and `useTauriEvent`. Event names are a fixed contract with Rust.
- Text: `t("domain.key")`. Add every new key to **both** `fr.json` and `en.json`, under the feature's top-level object.
- Styling: Tailwind v4. Reuse `components/ui` before writing a new primitive.
- Tests: colocated `*.test.ts` next to pure logic (see `features/kanban/logic.test.ts`).
- Colors: theme tokens only (`bg-canvas|sunken|surface|hover`, `border-line|line-strong`, `text-ink|ink-2|ink-3`, `accent`, `accent-soft`, `on-accent`), defined in `src/index.css`. No raw `zinc-*`/`indigo-*`, no `dark:` for neutrals. Tailwind red/amber/emerald only to carry meaning (REC, error, late, verified).
- Type: weights 400/500 only, no uppercase tracked labels. Times, durations, dates and counts use `font-mono tabular-nums` (the "tape counter" signature).
- Reads: `useQuery(q.<entity>.<name>(...))` from `src/lib/queries.ts`. Never write a `queryKey` by hand; add the read to `q` first.
- Errors: `onError: toastError` (components/ui) or `errMsg(e)` (lib/api). Never `String(e)`.
- Shared blocks: `Panel`, `Muted`, `Kbd`, `Tabs variant="segmented"` live in `components/ui`; `TaskList`/`TaskRow` in `features/tasks/TaskRow.tsx`; `NoteRow` in `features/notes/noteUi.tsx`. Features import these, never another feature's page.

**General**
- Smallest change that works. Reuse existing helpers. No new dependency when a few lines do.
- Deliberate shortcuts get a `ponytail:` comment that names the limit and the upgrade path. `RESTE_A_FAIRE.md` lists the current ones.
- Do not edit generated or vendored output: `dist/`, `node_modules/`, `desktop/gen/`, `desktop/target/`.

## Security rules (non-negotiable)

- Secrets (HF token, SMTP password, API keys) live only in Windows Credential Manager via `keyring` (`src/secrets.rs`, service `ai-note`). Never put them in the DB, settings exports, backups, logs, or the repo.
- Logs never contain note text, transcripts, or audio (L-07). Do not log `content`, `transcript`, or `text` fields.
- AI providers: HTTPS required. Plain HTTP only for `localhost` / `127.0.0.1`.
- File paths from the frontend: accept only paths chosen through `plugin-dialog`. Validate zip entries on restore (no `..`, no zip-slip).
- Keep Tauri capabilities minimal per window. Do not widen the asset scope beyond the audio folder.
- Public repo: no `.env`, `*.db`, `*.flac`, or private signing keys in commits.

## Product constraints

- No always-on listening, no global keyboard hook: `RegisterHotKey` only (L-01, L-09).
- At most one automatic e-mail per day (L-11).
- Notes are never purged automatically (L-06).
- Re-analysis keeps AI tasks that the user edited (L-04).
- Offline: capture always works. Jobs wait in the queue until the network returns.
- Targets: idle RAM < 150 MB, recording start < 300 ms, main window < 1 s.

## Git

- Branch: `main`. Conventional Commits (`feat:`, `fix:`, `chore:`…).
- Release: bump `version` in `package.json`, `desktop/Cargo.toml`, and `desktop/tauri.conf.json`, then push a `vX.Y.Z` tag. `release.yml` builds and publishes.
