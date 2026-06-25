# AGENT.md

Guidance for AI agents working in this repository.

## What this is

`sched` is a single-binary Rust CLI (installed binary name: **`s`**) that creates
Google Calendar events. It does **not** call any Google API directly — it builds
a prompt and shells out to the `claude` CLI, which has the Google Calendar MCP
tools, and lets Claude do the parsing and creation.

## Layout

- `src/main.rs` — all logic in one file: arg parsing (`clap` derive), input
  resolution, clipboard-image-to-PNG encoding, prompt building, and the
  `claude` subprocess invocation.
- `Cargo.toml` — package `sched`, binary `s`.

## Key behaviors (preserve these)

- **Input precedence:** arguments → piped stdin (only when stdin is not a TTY) →
  clipboard (text first, then image). An empty arg list and empty/no stdin fall
  through to the clipboard.
- **Image input:** clipboard images are written to a temp PNG (`tempfile`). The
  `NamedTempFile` must stay alive until `claude` exits, and `--add-dir <dir>` is
  passed so `claude` can read it.
- **claude invocation:** `claude -p --model <model> --allowedTools Read
  mcp__claude_ai_Google_Calendar__list_calendars
  mcp__claude_ai_Google_Calendar__create_event [--add-dir <dir>] "<prompt>"`.
  Keep tool access scoped — do not add a permission bypass. `Read` is only there
  so image input can be read.
- **Prompt:** instructs Claude to use Google Calendar, rough-match the calendar
  name (default `Family`), resolve relative dates against the injected local
  date/time, and print a one-line confirmation. The model defaults to the latest
  Sonnet via the `sonnet` alias.
- The tool propagates `claude`'s exit code and prints errors to stderr prefixed
  with `sched:`.

## Build & check

```sh
cargo build
cargo run -- --help
```

To verify the invocation without creating a real event, stub `claude` on PATH
with a script that echoes its args and run with `-v`.

## Caution

Running `s` against a real environment creates a real calendar event (no
preview/confirm). Use a clearly disposable test event and delete it afterward.
