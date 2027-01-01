<div align="center">
  <img alt="gray-session" src="assets/icon.svg" width="120" height="120" />
  <h1>gray-session</h1>
  <p><strong>Session utilities in one sidecar: bookmarks, friendly names, HTML export, handoff prompts, summarize.</strong></p>
  <p>
    <a href="https://gray.alignment.id">Website</a> ·
    <a href="https://github.com/vstaln/gray-session">Source</a> ·
    <a href="https://github.com/vstaln/gray">gray</a>
  </p>
  <p>
    <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-1c1c20?style=flat-square&labelColor=0a0a0b" /></a>
    <a href="https://www.rust-lang.org"><img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-rust-1c1c20?style=flat-square&labelColor=0a0a0b&logo=rust&logoColor=d4a373" /></a>
    <img alt="gray plugin" src="https://img.shields.io/badge/gray-plugin-1c1c20?style=flat-square&labelColor=0a0a0b&color=7aa2f7" />
  </p>
</div>

<br/>

```bash
gray plugin install session
```

| Part | What it does | Tool and commands | Files |
|---|---|---|---|
| `bookmark` | Marks a point in a chat and gives you the command to go back to it | `bookmark`, `/bookmark`, `/bookmarks` | `~/.gray/bookmarks.jsonl` |
| `share` | Saves a chat as one HTML page | `share`, `/share` | reads `~/.gray/sessions/`, writes `~/.gray/share/` |

## Moving from the older parts

Version 0.2 dropped three parts, because Gray does their work itself now. Their
files in `~/.gray/` are left alone.

| Part | Use this instead |
|---|---|
| `session-name` (`/name`) | Gray names chats itself. |
| `summarize` (`/summarize`) | Ask in the chat. Gray also summarizes long chats as they fill up. |
| `handoff` (`/handoff`) | `/continue` from the essentials plugin. |

## Build from source

```sh
cargo build --release
gray plugin check ./target/release/session
```

## License

MIT
