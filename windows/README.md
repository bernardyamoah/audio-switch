# Audio Switch for Windows

A small window at the bottom of the screen to pick the sound output or microphone, for the whole computer or for one app, opened with Ctrl + Alt + O or keys you choose. It is one small file with nothing to install. While its window is closed it only waits for the hotkey.

## Run

Download `Audio-Switch-Windows.zip` from the [latest release](https://github.com/bernardyamoah/audio-switch/releases/latest), take `Audio Switch.exe` out of it, put it in a folder where it can stay, and start it. The first time it asks whether to start with Windows, so that Ctrl + Alt + O also works after a restart. Then the window opens, and a speaker icon appears next to the clock. Windows may hide new icons behind the small arrow there.

Windows may warn you the first time, because the file is not signed. Choose More info, then Run anyway, only if you got it from this repo or built it yourself.

- The arrow keys or Tab move (in the Classic design Up, Down or Tab), Return switches, Esc clears the search or closes. Shift or Ctrl with Left or Right is for the text you type.
- The first output not in use is already highlighted, so the hotkey and then Return swaps between two.
- Click the icon to open the window. Right-click it for the settings, to start Audio Switch with Windows, to check for updates, or to quit.
- The gear, or Ctrl + , while the window is open, leads to the settings: the shortcut, Start with Windows, the design, updates, and a Reset for each open app with its own speaker. Tab or Up and Down move there, Space or Return presses, and Esc goes back.
- To change the shortcut, press it in the settings and then the new keys, with Ctrl or Alt among them. Esc cancels, and Delete turns it off.
- Prefer the look of version 1.2, a list in the middle of the screen? Choose Classic in the settings, or under Design in the icon's menu. It counts from the next time the window opens, and New brings the cards back.
- It asks about starting with Windows only once. You can change that at any time in the settings or the icon's menu, and if you move the file, tick Start with Windows again.

If another program already uses the shortcut, Audio Switch tells you. You can still open it from the icon, and choose other keys in the settings. While you choose, keys that another program has go to that program and not to Audio Switch. Windows treats AltGr as Ctrl + Alt, so where AltGr with the key of the shortcut types a letter, such as AltGr + O on a Polish keyboard, Audio Switch takes that letter while it runs. A shortcut with only one of Ctrl and Alt avoids that.

It goes online only when you choose Check for Updates… in the icon's menu or press Check in the settings. Then it asks GitHub for the newest version, and if there is a newer one it offers to open the download page. It installs nothing by itself, and it keeps no log. The only things it saves are the Start with Windows setting, that you have answered the question about it, the Classic design if you choose it, and the shortcut if you change it. To remove it, set your apps back to Default (see below), untick Start with Windows, quit, and delete the file. What is left is one small registry key, which this command removes:

```
reg delete "HKCU\Software\Audio Switch" /f
```

## One app on its own speaker

This part is a beta. Music can go to one speaker and a game to another. Under Apps, the window shows each app that has sound open, even if it is quiet right now, with the speaker it is set to. An app without an icon of its own shows a small window.

1. Choose the app and press Return.
2. Choose a speaker and press Return. Default makes the app follow the computer again.

Esc or the round button goes back to the first view. So does Backspace when the search is empty.

- Windows remembers the choice, also after a restart. Audio Switch does not save it.
- A closed app is not shown. To set it back to Default, open it and play something first. Or press Reset in Windows' Volume mixer (Settings, System, Sound), which resets every app.
- Windows keeps the choice for the app's program file. An app that updates into a new folder can lose it.
- Apps that run inside the same program, such as WebView2 or Java, can show up as one app and share one speaker.
- The choice is for the whole app. You can't send one Chrome tab to a different speaker from the others.
- An app that is already playing may stay on its old speaker. Windows moves some sound at once and leaves the rest to the app. If the sound stays put, restart the app.
- An app with its own speaker setting may ignore this one.
- An app shows Not connected if its speaker is away. Until it is back, Windows normally plays the app on the default.
- This uses a part of Windows that Microsoft does not document, so an update could break it. If Windows does not have it, no apps are shown.

## Build

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cd windows
cargo build --release
```

The file is `target\release\audio-switch.exe`. `cargo test` runs the checks, on a Mac too. `cargo build --release --features demo` builds a version with made-up devices, for screenshots.

One test switches real devices and moves the sound of real programs. It needs two outputs, plays a faint tone and changes the computer's sound settings while it runs, so you have to ask for it: `cargo test -- --ignored --nocapture`. That also asks GitHub once for the newest version.

## Not tested yet

It was written without a Windows computer. These need a try on a real one:

- real speakers, headphones and Bluetooth, since the tests only have a virtual sound card
- giving Chrome, Spotify, a game or a Store app its own speaker
- two apps playing on two speakers at the same time
- a program that runs from a network drive
- unplugging a device while the window is open
- shortcuts with AltGr, and on keyboards for other languages
- screens with different scaling, and how smoothly the window moves on them
- typing with an input method, such as Japanese
- Narrator
- Windows 10

## Licence

MIT, see [LICENSE](../LICENSE). The icons are from [Solar](https://www.figma.com/community/file/1166831539721848736) (Line Duotone) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
