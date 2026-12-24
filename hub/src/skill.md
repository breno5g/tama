---
name: tama-hub
description: Reach the user on their phone from this computer through tama-hub - notify them, ask a question and wait for the answer, show them a file or a local page, or show the progress of a long job. Use when a long task ends, when a script needs a decision while the user is away, or when the user asks to be told on the phone.
---

# tama-hub

The user follows this computer from their phone. These commands reach it. All
of them print nothing and exit 0 when they work, unless noted.

```bash
tama-hub notify "backup done" --title Backup       # also --from, --link URL, --image FILE, --error, --silent
tama-hub show out/screen.png "New home screen"     # a preview in this conversation, opened with a tap; also a port or http://localhost:8000/page.html
tama-hub ask "Deploy now?" --options yes,no --timeout 10m   # waits, prints the answer; fails without one
tama-hub job start build "Building"                # a live line on the phone
tama-hub job update build "linking" --percent 40
tama-hub job end build "3 warnings"                # becomes a notice; --error if it failed
```

- Your own questions and permission requests already reach the phone: do not
  repeat them with `ask`. It is for scripts.
- When you would open a file or a page for the user to look at, `show` it as
  well. An HTML file that loads other files needs a local server: `show` its
  address, and keep the server running while they look. What it prints is what
  puts it in the conversation: run it directly, and do not hide its output.
- One notice per outcome, not per step; use `job` for progress.
- No secrets in notices: they show on the lock screen once unlocked.
- If a command fails, run `tama-hub doctor` and tell the user what it says. Do
  not run `setup`, `pair`, `revoke` or `token` unless the user asks.
