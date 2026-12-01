# Security and privacy

Cat Key is a keyboard-shortcut app, so it has to do things that antivirus programs watch closely. This page says exactly what it does, what it never does, and how to check the download yourself.

## What Cat Key does on your computer

- **Reads key presses** (a system keyboard hook) so it can spot your shortcuts, and **sends key presses** so it can run them. Nothing you type is saved or sent anywhere. The optional key log in Settings → Try a shortcut stays in memory until you save it yourself.
- **Starts with your computer**, if you leave that on (a normal startup entry). Only if you switch on **Works in admin apps** does it add one scheduled task, "CatKey (admin)", so it can start with admin rights without asking every time. Switching that off removes the task.
- **Keeps its settings and counts** in its own folder (`%APPDATA%\CatKey` on Windows, `~/Library/Application Support/CatKey` on a Mac): your shortcuts, how often each ran, which apps you used shortcuts in per day, and the names of buttons the shortcut coach gave a tip for. These files never leave your computer.
- **Takes screenshots and recordings** only when you press its capture shortcut. They stay in that same folder.

## What it connects to

The Cat Key program itself contains no network code at all (on Windows it does not even load the system's networking libraries). Two things go online, both to GitHub and nowhere else:

1. **Updates.** Cat Key asks `github.com/MasterfullyClaw/CatKey/releases/latest` which version is newest, using the system's own `curl`. When you update, it downloads the installer from that same releases page and runs it with its progress window showing.
2. **The pack store and leaderboard.** The window reads two public lists from `raw.githubusercontent.com/MasterfullyClaw/CatKey`. The window is not allowed to contact any other address.

There is no account, no analytics and no telemetry.

## Packs from other people

- Packs in the store can only remap keys. A store pack can never open a program or type text; this is enforced when a pack is published and again inside the app.
- A pack you paste, open from a file or receive from an AI app can include shortcuts that open a program or type text. Those are shown with exactly what they open or type, and they are never ticked for you.

## Why an antivirus may warn about it

The releases are not code-signed yet, and an unsigned program that reads the keyboard, types keys and starts with Windows looks like spyware to a scanner that judges by behaviour. That is a false alarm, and you can check it:

- **Compare the fingerprint.** Every file on the [releases page](https://github.com/MasterfullyClaw/CatKey/releases) shows its SHA-256. On Windows, run `Get-FileHash .\CatKey-Setup-x64.exe` in PowerShell and compare.
- **See where it was built.** Releases are built by GitHub's own servers from this repository (`.github/workflows/build.yml`) and uploaded by `github-actions[bot]`, never from someone's own computer.
- **Scan it.** Upload the installer to [virustotal.com](https://www.virustotal.com) to see what about 70 scanners say.
- **Build it yourself.** See "Build from source" in the README.

## Reporting a problem

Found a security problem? Please open an issue titled "Security:" saying only that you have something to report, and we'll arrange a private way to share the details.
