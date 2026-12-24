<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/banner-light.svg">
    <img src="docs/images/banner-dark.svg" width="480" alt="tama, with a pixel-art owl that blinks">
  </picture>
</p>

<p align="center">Answer Claude Code from your phone. Keep a pet in your terminal.</p>

<p align="center">
  <a href="https://github.com/breno5g/tama/releases/latest"><img src="https://img.shields.io/github/v/release/breno5g/tama?label=android&color=118a5c" alt="Latest Android release"></a>
  <a href="https://github.com/breno5g/tama/actions/workflows/tests.yml"><img src="https://github.com/breno5g/tama/actions/workflows/tests.yml/badge.svg?branch=main" alt="Tests"></a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/wide-light.png">
    <img src="docs/images/wide-dark.png" alt="tama on a tablet: the conversations on the left, one waiting for permission to edit a file in the middle, and the changed code on the right.">
  </picture>
</p>

Claude Code stops to ask, and you're not at your desk. tama brings the question to your phone, with
the whole diff or command next to the buttons. The dialog stays open in the terminal too: whoever
answers first wins, and nothing is ever approved by itself.

It started as a tamagotchi for the terminal, and that pet still lives here.

| Part | What it does | Docs |
|---|---|---|
| **Hub** | Runs on your computer, follows your Claude Code sessions and serves the page you open on the phone | [hub](hub/README.md) |
| **Android app** | Opens that page and adds notifications you can answer, voice, camera and a widget | [android](android/README.md) |
| **Terminal pet** | A pixel-art pet that speaks, asks and shows progress for your scripts. Works on its own | [terminal](docs/terminal.md) |

<sub>The hub's page, the app and the detailed docs are in Portuguese. The terminal pet speaks Portuguese and English.</sub>

## From your phone

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/list-light.png">
    <img src="docs/images/list-dark.png" width="32%" alt="The list: a request to edit a file, with its diff and the buttons to deny or allow, above the running conversations.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/chat-light.png">
    <img src="docs/images/chat-dark.png" width="32%" alt="A conversation: Claude explains the bug and asks to edit the file.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/code-light.png">
    <img src="docs/images/code-dark.png" width="32%" alt="The uncommitted changes of a project, with coloured code.">
  </picture>
</p>

- **Answer** permissions, questions and plans, from the notification or the page.
- **Talk** to sessions running in tmux: send messages, photos and files, dictate, stop a turn or
  rewind to an earlier message.
- **Use the terminal** with your own keys and gestures, and arrange tmux windows and panes.
- **Read the code**: diffs, files, commits, branches and pull requests.
- **Open local servers** running on your computer, and comment on the elements of the page.
- **Keep an eye** on usage, cost, plan limits and the computer's health.
- **Hear from your scripts** with `tama-hub notify`, `ask`, `show` and `job`.

## Getting started

You need Linux with [Rust](https://rustup.rs), `tmux`, `curl` and [Tailscale](https://tailscale.com),
plus a device with Android 12 or newer on the same Tailscale account.

**1. On your computer**

```bash
git clone https://github.com/breno5g/tama && cd tama
cargo install --path hub      # installs tama-hub
tama-hub setup                # adds the hooks to Claude Code, with a backup
tama-hub service install      # runs in the background and starts with the system
tama-hub pair                 # shows the QR code that connects a device
```

**2. On your phone**

Install the `.apk` from the [latest release](https://github.com/breno5g/tama/releases/latest), open
the app and tap **Ler QR code**. Without the app, the camera opens the page in the browser, with no
notifications.

**3. Restart the Claude Code sessions that were already open.** Only new ones have the hooks. If
something doesn't work, `tama-hub doctor` tells you what to fix.

> [!IMPORTANT]
> A paired device can approve commands and type in your sessions, which is the same as using your
> computer. It talks to the hub straight through Tailscale, and the hub doesn't listen on your local
> network. If you lose the device, run `tama-hub revoke all`.

## The terminal pet

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/pets-light.svg">
    <img src="docs/images/pets-dark.svg" alt="The eleven pets: cat, dog, bunny, dragon, ghost, frog, owl, fox, penguin, octopus and panda.">
  </picture>
</p>

Pick one of eleven species, name it, and feed it, wash it or play with it. It gets hungry while you
work, and it speaks for any program that can run a command:

```bash
cargo install --path .
tama                                             # pick a species and a name
tama say "deploy finished!" --type success       # from another terminal
tama ask "ship it?" --options yes,no             # waits, then prints the answer
tama watch cargo test                            # reports how it went
tama pomodoro 25m --break 5m                     # the pet naps on your breaks
```

It also takes messages over HTTP and runs on Termux.

## Development

| Folder | What's in it | Tests |
|---|---|---|
| `src/` | the terminal pet, in Rust | `cargo test` |
| `hub/src/` | the hub, in Rust | `cd hub && cargo test` |
| `hub/web/` | the hub's page, in JavaScript with no build step | `node --test hub/web/` |
| `android/` | the app, in Kotlin | `cd android && ./gradlew testDebugUnitTest lintDebug` |
| `scripts/` | Claude Code hooks for the pet, and the Termux setup | |
| `design/` | prototypes of the screens | |

Every push runs all of these tests, and a `v*` tag [publishes the app](android/README.md#lançando-uma-versão).
[DESIGN.md](DESIGN.md) holds the design decisions, and [docs/PARITY.md](docs/PARITY.md) what's done and
what was left out.

The owl, the colours and the fonts come from **Graticule**, the design system of my family of apps.
