# sched

A small Rust CLI that turns clipboard, stdin, or argument input into a **Google
Calendar** event. It doesn't talk to the Google API itself — it shells out to
the [`claude`](https://docs.claude.com/en/docs/claude-code) CLI (which already
has access to your Google Calendar) and lets Claude parse the input and create
the event.

The installed binary is named **`s`**.

## How it works

1. Resolve input by precedence: **arguments → piped stdin → clipboard**
   (clipboard text first, then a clipboard image).
2. A clipboard image is encoded to a temporary PNG.
3. Build a prompt asking Claude to add the event to Google Calendar, on a
   roughly-matched calendar, using your local date/time.
4. Run `claude -p` with tool access scoped to the Google Calendar MCP tools
   (plus read-only `Read` for image input) and print the confirmation.

## Install

```sh
cargo install --path .
```

This puts the `s` binary on your PATH (via `~/.cargo/bin`).

### Requirements

- The [`claude`](https://docs.claude.com/en/docs/claude-code) CLI, installed and
  on your PATH, already authorized to access your Google Calendar (via the
  Google Calendar MCP integration).

## Usage

```sh
# From the clipboard (text or image) — the default with no input:
s

# From arguments:
s "lunch with Sam tomorrow 12:30pm"

# From stdin:
echo "dentist Friday 9am" | s

# Choose a different calendar (matched roughly, not exactly):
s -c work "standup 10am Monday"

# Override the model (default is the latest Sonnet):
s -m opus "team offsite next Thursday all day"

# See the exact claude invocation:
s -v "coffee with Alex at 3"
```

### Options

| Flag | Default | Description |
| --- | --- | --- |
| `[INPUT]...` | — | Event description. If omitted, stdin (when piped) or the clipboard is used. |
| `-c, --calendar <NAME>` | `Family` | Target calendar, matched roughly by name. |
| `-m, --model <MODEL>` | `sonnet` | Model passed to `claude` (`sonnet`, `opus`, `haiku`, or a full model id). |
| `-v, --verbose` | — | Print the full `claude` invocation before running it. |

## Notes

- Events are created immediately — there is no preview/confirm step.
- Calendar matching is done by Claude using its calendar access; if no calendar
  is a reasonable match it falls back to your primary calendar and says so.

## License

MIT
