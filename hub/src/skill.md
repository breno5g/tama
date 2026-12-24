---
name: tama-hub
description: Reach the user on their phone from this computer through tama-hub - notify them, ask a question and wait for the answer, or show the progress of a long job. Use when a long task ends, when a script needs a decision while the user is away, or when the user asks to be told on the phone.
---

# tama-hub

The user follows this computer from their phone. These commands reach it. All
of them print nothing and exit 0 when they work, unless noted.

```bash
tama-hub notify "backup done" --title Backup       # also --from, --link URL, --image FILE, --error, --silent
tama-hub ask "Deploy now?" --options yes,no --timeout 10m   # waits, prints the answer; fails without one
tama-hub job start build "Building"                # a live line on the phone
tama-hub job update build "linking" --percent 40
tama-hub job end build "3 warnings"                # becomes a notice; --error if it failed
```

- Your own questions and permission requests already reach the phone: do not
  repeat them with `ask`. It is for scripts.
- One notice per outcome, not per step; use `job` for progress.
- No secrets in notices: they show on the lock screen once unlocked.
- If a command fails, run `tama-hub doctor` and tell the user what it says. Do
  not run `setup`, `pair`, `revoke` or `token` unless the user asks.
