## Cat Key 1.14.1: nothing hidden

**⬇ [Download for Windows](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-Setup-x64.exe)** or the [portable exe](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-portable-x64.exe) · **[Download for Mac](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-mac.dmg)** (Apple Silicon and Intel, macOS 11+).

A clean-up after a full security check of the code, every library and the released files. Nothing harmful was found; this version removes the things that made Cat Key look suspicious to antivirus programs.

- **No hidden PowerShell.** Cat Key used to start PowerShell out of sight to find the ChatGPT and Claude apps in the Start menu. It now asks Windows directly.
- **Updates in the open.** Updating used to run a hidden script. Now Cat Key downloads its own installer from this page and runs it with its progress window showing; the installer closes Cat Key, replaces it and opens it again.
- **No command-window tricks** when leaving admin mode.
- **Packs:** store packs can only remap keys (checked inside the app too). A shortcut from a pasted, opened or AI-sent pack that opens a program or types text now shows exactly what it opens or types, and is never ticked for you.
- **Mac:** the updater no longer touches the "downloaded from the internet" flag.
- New: [SECURITY.md](https://github.com/MasterfullyClaw/CatKey/blob/main/SECURITY.md) says exactly what Cat Key does, what it connects to, and how to check a download yourself.

**Mac, first open:** Cat Key isn't notarized by Apple yet. Open it once, then System Settings → Privacy & Security → **Open Anyway**. If that goes round in circles, paste this into Terminal: `xattr -dr com.apple.quarantine "/Applications/Cat Key.app" && open "/Applications/Cat Key.app"`.
