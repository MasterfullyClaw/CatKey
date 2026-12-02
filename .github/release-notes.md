## Cat Key 2.10.2: Start and Cat Finder open every time

**⬇ [Download for Windows](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-Setup-x64.exe)** or the [portable exe](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-portable-x64.exe) · **[Download for Mac](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-mac.dmg)** (Apple Silicon and Intel, macOS 11+).

- **Fixed: one click could quietly stop most of Cat Key.** Clicking the Cat Taskbar's Start eye (the first time after starting) or its Cat Finder button could lock up the link between Cat Key's windows and the app. Nothing looked broken, but from then on Cat Start and Cat Finder never opened, the live wallpaper didn't change, pictures in Settings stayed blank, buttons such as **Allow** for admin mode did nothing, and taskbar icons were cut off when they rose. Both buttons now open their window the safe way.
- **Cat Taskbar, lots of apps**: the scroll line is gone. Where there are more apps to scroll to, the icons **fade out** at that end instead of being cut, and an icon that rises is never trimmed.
- **The Windows key alone** opens Cat Start even if Cat Key never saw the key let go the time before (after the lock screen, or over a window that runs as administrator).
- If the app ever stops answering again, it now says so in its log, and every release is checked by pressing Start and Cat Finder the way the taskbar does.
- From 2.10: **our paintings as live wallpapers**, one for every cat from the memes, and **Follows your cat**. Cat Start and Cat Finder take your cat's colour straight away.

**Mac, first open:** Cat Key isn't notarized by Apple yet. Open it once, then System Settings → Privacy & Security → **Open Anyway**. If that goes round in circles, paste this into Terminal: `xattr -dr com.apple.quarantine "/Applications/Cat Key.app" && open "/Applications/Cat Key.app"`.
