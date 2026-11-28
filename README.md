# Vly Chat

A private, native desktop client for the **Vly AI Gateway** — written in Rust, rendering with
`egui`, and built as a single Windows executable. No Electron, no browser engine, no installer
that phones home.

## What it is

Vly Chat is a focused chat client for models served by [vly.ai](https://vly.ai). It talks to the
gateway's OpenAI-compatible endpoint, discovers every text model your deployment token can use,
and keeps your conversations as plain JSON files on your own PC.

- **Native and small** — one `vly-chat.exe`, roughly 10 MB, no runtime to install.
- **Local first** — history, settings and search are files under `%APPDATA%\VlyChat`.
- **Credential safe** — the API key lives in Windows Credential Manager, never in a config file.
- **No telemetry** — the only outbound requests are the ones you trigger.

## Features

**Chat**
- Streaming responses with a live output cursor and a hard **Stop** that aborts the HTTP request.
- Markdown rendering: headings, lists, tables, quotes, links, inline code and fenced code blocks
  with syntax highlighting and a per-block **Copy** button.
- Copy any message, edit a previous message and resend, regenerate the last answer, timestamps,
  token usage and latency for every reply.
- Conversation history with day grouping, full-text search across messages, inline rename and
  delete, automatic saving after every turn.
- Attach files from your PC (or drag them onto the composer) to give the model context. Files are
  read only when you attach them, up to 192 KB each and 768 KB per message.

**Models**
- The model list is fetched live from `GET /v1/llm/models` — nothing is hardcoded, so new models
  appear as soon as your key can reach them.
- Searchable selector with provider, context window, pricing and tags when the gateway reports them.
- Switch model per conversation or set a default for new chats.
- Generation settings are shown only for models that advertise them (temperature, max output
  tokens), and an unsupported setting is never sent.

**Desktop**
- Dark, light and system themes, adjustable font size, collapsible sidebar, reduced-motion option.
- Keyboard: `Ctrl+N` new chat, `Ctrl+B` sidebar, `Ctrl+,` settings, `Enter`/`Ctrl+Enter` send,
  `Esc` closes overlays or stops generation.

## The interface

A 268 px conversation sidebar on the left (history grouped by day, search at the top, connection
status at the bottom), a single centered column of messages with a maximum width of 780 px, and a
composer pinned under it. The top bar holds the sidebar toggle, the conversation title, the model
selector and the settings and about buttons. Dark and light palettes are the same layout with
inverted neutrals.

Screenshots are not checked into this repository: it is built and released from a headless Linux
CI machine that has no display and no Windows desktop to capture. Run the app once on Windows to
add `docs/screenshot-dark.png` and `docs/screenshot-light.png` if you want them here.

## Requirements

- Windows 10 or Windows 11, 64-bit.
- A Vly deployment token (from the [vly.ai](https://vly.ai) dashboard → deployment → integrations).
- An internet connection for model calls; your history stays readable offline.

## Install

Download `vly-chat.exe` from the [latest release](../../releases/latest) and run it. The binary is
portable — copy it anywhere, no installer and no registry entries beyond what Windows needs.

## Build from source

```powershell
git clone https://github.com/itriedcoding/ai-local.git
cd ai-local
rustup target add x86_64-pc-windows-gnu   # or use the MSVC toolchain
cargo build --release
```

The executable is written to `target\release\vly-chat.exe`.

Cross-compiling from Linux (how the release asset in this repository was built):

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64 binutils-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

Run the tests with `cargo test`. One additional test hits the live gateway to prove that an invalid
key is rejected properly:

```bash
cargo test -- --ignored live_gateway
```

## Configuration

### API key

Open **Settings → Vly API key**, paste the deployment token and press **Save key**. The app verifies
it by listing models, then shows the name of every model you can use. The key is written to Windows
Credential Manager as a generic credential (`VlyChat/vly-api-key`) in the current user's vault, and
is only kept in memory while the app runs. **Remove** deletes it from the vault.

Nothing is ever written to disk, to logs, or to the repository. If you find a key in a settings file
or a log line, that is a bug.

### Gateway endpoint

The base URL is `https://integrations.vly.ai/v1/llm` and is documented in `src/api/vly.rs`. For
local experiments it can be overridden with the `VLY_GATEWAY_URL` environment variable; there is no
UI for it because normal use never needs one.

### Data locations

| Path | Contents |
| --- | --- |
| `%APPDATA%\VlyChat\settings.json` | theme, font size, default model, system prompt, generation defaults |
| `%APPDATA%\VlyChat\index.json` | conversation list used for fast startup (rebuilt if missing) |
| `%APPDATA%\VlyChat\conversations\<id>.json` | one file per conversation, plain readable JSON |
| `%APPDATA%\VlyChat\logs\app.log` | startup and error lines only; no message text, no keys |

Deleting the folder resets the app. **Settings → Data & privacy → Clear all conversations** removes
every conversation while keeping your preferences.

## Privacy

- Conversations never leave the machine except as the messages of a request you send, trimmed to the
  context budget (`48,000` characters by default, configurable in code).
- Attachments are read from disk only when you pick them and are sent as part of that one message.
- No analytics, crash reporting, auto-update pings, or remote configuration.
- The only hosts contacted are `integrations.vly.ai` (chat and model list) and, if you click it, the
  link you clicked in the About page.

## Architecture

```
src/
  main.rs          eframe entry point, window setup
  app.rs           application state, settings, key management
  app_loop.rs      frame loop, worker events, actions, request building, search
  api/             gateway client: errors, SSE decoder, model parsing, HTTP
  worker.rs        dedicated networking thread with a tokio runtime, cancellable requests
  model.rs         conversation/message/settings/model types
  storage.rs       atomic JSON persistence and index rebuild
  secrets.rs       Windows Credential Manager integration
  files.rs         user-initiated file reading with size limits
  theme.rs         palette, typography, egui style
  ui/              shell, sidebar, chat list, composer, settings, about, dialogs,
                   markdown parser, code highlighter, markdown renderer, icons
```

The UI thread never blocks: requests run on a background runtime and report progress over a channel,
so streaming stays smooth and **Stop** takes effect within a quarter second.

## Known limits

- Text generation only. Image, audio and embedding models are filtered out of the selector.
- One API key at a time; there is no account system.
- Attachments are text files (source code, config, notes). Binary files are refused with a message.

## License

MIT — see [LICENSE](LICENSE). Bundled IBM Plex fonts are licensed under the SIL Open Font License
(`assets/fonts/OFL.txt`).

Vly Chat is an independent client. Model traffic is billed by vly.ai under your own deployment.
