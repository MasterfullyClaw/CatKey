## Cat Key 2.12: a keyboard that always hears you, your voice in recordings, a lighter Cat Key

**⬇ [Download for Windows](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-Setup-x64.exe)** or the [portable exe](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-portable-x64.exe) · **[Download for Mac](https://github.com/MasterfullyClaw/CatKey/releases/latest/download/CatKey-mac.dmg)** (Apple Silicon and Intel, macOS 11+).

**The keyboard**
- **"Can't hear your keyboard" is fixed.** Cat Key's back-up ear on the keyboard had been taken over by the window library when the app started, so when Windows stopped calling the keyboard hook nothing noticed for a while. It hears the keyboard again, puts the hook back within a second of a missed key, and if that doesn't help, starts the keyboard part over by itself. Typing into an app that runs as administrator no longer counts as a problem.
- **Recording a shortcut works even if Windows has stopped handing keys to Cat Key**: the window listens to its own keys too.
- The recorder says plainly: **Cat Key only records keys while the box is listening, and never saves or sends what you type.**
- The log now has the time on every line, and says how long Windows waits for keyboard hooks, to find the next problem faster.

**Recording**
- **The microphone switch sits in the controls beside the island**: turn it on or off part way through a recording, with its level moving live. Turned on, it's on for the next recordings too.
- **If Windows (or macOS) keeps the microphone from apps**, a small window says so and takes you straight to the right setting.

**Lighter and smoother**
- **Hidden windows sleep.** Cat Start, Cat Finder, the switcher, the recording controls and Cat Key's own window (in the tray) kept drawing while out of sight; now they cost next to nothing until they show again. Spare windows that haven't been used for a few minutes close, and open again when needed.
- **The Cat Island is smooth again**: it no longer redraws itself every second (that restarted its blink and equalizer), and working out its shape costs a hundredth of what it did.
- **Changing your cat no longer makes the widgets flash** or every window on the screen redraw: settings only touch what changed.
- The **3D wallpaper scenes are gone** (they kept the graphics card busy). Our paintings and your own pictures and videos stay.
- The **computer widget shows the graphics card** too.

**The app**
- **Silent** and **Support** are in the title bar, beside the purr. Support's list of ways to help is never cut off, and the sidebar no longer scrolls sideways.
- **Sync wallpaper**, beside the cats on your Profile: on, your cat's painting is the wallpaper and changes with your cat; off, change cats and the wallpaper stays.

**Cat Taskbar and Cat Start**
- **Task Manager** is on the taskbar's right-click menu and at the bottom of Cat Start.
- Tooltips and the tray panel on the right side no longer leave pieces of themselves behind.
- The switcher's paws check where they are and put themselves back if something moved them.

**Cat Finder**
- **Review**, on the right: pick something and see it up close, a picture or video's preview with everything about it (kind, size, resolution, length, created, modified, opened, where). Pick several to see how many, what kinds and how big. Fold it away with its button or Alt + P.
