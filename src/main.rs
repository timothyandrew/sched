//! `sched` — turn clipboard / stdin / argument input into a Google Calendar
//! event by shelling out to the `claude` CLI, which has access to the Google
//! Calendar MCP tools and does the actual parsing and event creation.

use std::io::{IsTerminal, Read, Write};
use std::process::Command;

use anyhow::{bail, Context, Result};
use clap::Parser;
use tempfile::NamedTempFile;

/// Schedule a Google Calendar event from your clipboard, stdin, or arguments.
///
/// With no input, the clipboard is used (text or image). Input can also be
/// piped via stdin or passed as arguments. The event is parsed and created by
/// the `claude` CLI.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Event description. If omitted, stdin (when piped) or the clipboard is used.
    input: Vec<String>,

    /// Target calendar. Matched roughly (not exactly) by name.
    #[arg(short, long, default_value = "Family")]
    calendar: String,

    /// Model passed to `claude` (e.g. sonnet, opus, haiku, or a full model id).
    #[arg(short, long, default_value = "sonnet")]
    model: String,

    /// Print the full `claude` invocation before running it.
    #[arg(short, long)]
    verbose: bool,
}

/// Resolved input: either text, or an image we've saved to a temp PNG.
enum Input {
    Text(String),
    /// PNG file on disk; held open so it isn't deleted before `claude` reads it.
    Image(NamedTempFile),
}

fn main() {
    if let Err(err) = run() {
        eprintln!("sched: {err:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args = Args::parse();
    let input = resolve_input(&args.input)?;
    let prompt = build_prompt(&args.calendar, &input);

    let mut cmd = Command::new("claude");
    cmd.arg("-p")
        .arg("--model")
        .arg(&args.model)
        .arg("--allowedTools")
        .arg("Read")
        .arg("mcp__claude_ai_Google_Calendar__list_calendars")
        .arg("mcp__claude_ai_Google_Calendar__create_event");

    // For an image, claude needs read access to the temp file's directory.
    if let Input::Image(file) = &input {
        if let Some(dir) = file.path().parent() {
            cmd.arg("--add-dir").arg(dir);
        }
    }

    // The prompt is sent via stdin rather than as a trailing argument: claude's
    // --allowedTools / --add-dir flags are variadic and would otherwise swallow
    // a positional prompt as another value.
    cmd.stdin(std::process::Stdio::piped());

    if args.verbose {
        eprintln!("sched: running {}", render_command(&cmd));
        eprintln!("sched: prompt (via stdin):\n{prompt}");
    }

    let mut child = cmd
        .spawn()
        .context("failed to run `claude` (is it installed and on PATH?)")?;

    child
        .stdin
        .take()
        .context("failed to open claude stdin")?
        .write_all(prompt.as_bytes())
        .context("failed to write prompt to claude stdin")?;

    let status = child.wait().context("failed to wait for claude")?;

    // Keep the temp image alive until claude has finished, then drop it.
    drop(input);

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

/// Resolve input by precedence: arguments → piped stdin → clipboard.
fn resolve_input(arg_input: &[String]) -> Result<Input> {
    if !arg_input.is_empty() {
        return Ok(Input::Text(arg_input.join(" ")));
    }

    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        let mut buf = String::new();
        stdin
            .lock()
            .read_to_string(&mut buf)
            .context("failed to read stdin")?;
        let trimmed = buf.trim();
        if !trimmed.is_empty() {
            return Ok(Input::Text(trimmed.to_string()));
        }
        // Empty pipe falls through to the clipboard.
    }

    read_clipboard()
}

/// Read the clipboard, preferring text, then falling back to an image.
fn read_clipboard() -> Result<Input> {
    let mut clipboard =
        arboard::Clipboard::new().context("failed to access the system clipboard")?;

    if let Ok(text) = clipboard.get_text() {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Ok(Input::Text(trimmed.to_string()));
        }
    }

    if let Ok(image) = clipboard.get_image() {
        return save_clipboard_image(image);
    }

    bail!("no input found: pass text as arguments, pipe via stdin, or copy text/an image to the clipboard");
}

/// Encode raw RGBA clipboard image data to a temp PNG file.
fn save_clipboard_image(image: arboard::ImageData) -> Result<Input> {
    let width = u32::try_from(image.width).context("clipboard image width too large")?;
    let height = u32::try_from(image.height).context("clipboard image height too large")?;

    let buffer: image::RgbaImage =
        image::ImageBuffer::from_raw(width, height, image.bytes.into_owned())
            .context("clipboard image data did not match its dimensions")?;

    let mut file = tempfile::Builder::new()
        .prefix("sched-clip-")
        .suffix(".png")
        .tempfile()
        .context("failed to create temp file for clipboard image")?;

    let mut png = Vec::new();
    buffer
        .write_to(
            &mut std::io::Cursor::new(&mut png),
            image::ImageFormat::Png,
        )
        .context("failed to encode clipboard image as PNG")?;
    file.write_all(&png)
        .context("failed to write clipboard image to temp file")?;
    file.flush().ok();

    Ok(Input::Image(file))
}

/// Build the prompt sent to `claude`.
fn build_prompt(calendar: &str, input: &Input) -> String {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S %:z (%A)");

    let details = match input {
        Input::Text(text) => format!("Event details:\n{text}"),
        Input::Image(file) => format!(
            "The event details are in the image at {}. Read that image and extract the event.",
            file.path().display()
        ),
    };

    format!(
        "You have access to my Google Calendar. Add a single event to it based on the \
details below.\n\n\
- Put the event on the calendar whose name best matches \"{calendar}\" (rough, \
case-insensitive match — not exact). If no calendar is a reasonable match, use my \
primary calendar and say so.\n\
- The current local date/time is {now}; resolve any relative dates against it.\n\
- Use my local timezone.\n\
- After creating the event, print ONE concise confirmation line: title — date/time — calendar used.\n\n\
{details}"
    )
}

/// Render a command roughly as a shell line, for `--verbose`.
fn render_command(cmd: &Command) -> String {
    let mut parts = vec![cmd.get_program().to_string_lossy().into_owned()];
    for arg in cmd.get_args() {
        let arg = arg.to_string_lossy();
        if arg.chars().any(char::is_whitespace) {
            parts.push(format!("{arg:?}"));
        } else {
            parts.push(arg.into_owned());
        }
    }
    parts.join(" ")
}
