# Audio Switch for Windows

A small window to pick the sound output or microphone, for the whole computer or for one app, opened with Ctrl + Alt + O. It is one small file with nothing to install. While its window is closed it only waits for the hotkey.

## Run

Download `Audio-Switch-Windows.zip` from the [latest release](https://github.com/bernardyamoah/audio-switch/releases/latest), take `Audio Switch.exe` out of it and start it. The window opens, and a speaker icon appears next to the clock. Windows may hide new icons behind the small arrow there.

Windows may warn you the first time, because the file is not signed. Choose More info, then Run anyway, only if you got it from this repo or built it yourself.

- Up, Down or Tab moves, Return switches, Esc clears the search or closes.
- The first output not in use is already highlighted, so the hotkey and then Return swaps between two.
- Click the icon to open the window. Right-click it to start Audio Switch with Windows, to check for updates, or to quit.
- If you move the file, tick Start with Windows again.

If another program already uses Ctrl + Alt + O, Audio Switch tells you, and you can still open it from the icon. On keyboards where AltGr + O types a letter, such as Polish, Audio Switch takes that key while it runs.

It goes online only when you choose Check for Updates… in the icon's menu. Then it asks GitHub for the newest version, and if there is a newer one it offers to open the download page. It installs nothing by itself, and it keeps no log. The only thing it can save is the Start with Windows setting. To remove it, set your apps back to Default (see below), untick Start with Windows, quit, and delete the file.

## One app on its own speaker

This part is a beta. Music can go to one speaker and a game to another. Under Apps, the window lists each app that has sound open, even if it is quiet right now, and the speaker it is set to. An app without an icon of its own shows a small window.

1. Choose the app and press Return.
2. Choose a speaker and press Return. Default makes the app follow the computer again.

Esc goes back to the first list. So does Backspace when the search is empty.

- Windows remembers the choice, also after a restart. Audio Switch saves nothing.
- A closed app is not in the list. To set it back to Default, open it and play something first. Or press Reset in Windows' Volume mixer (Settings, System, Sound), which resets every app.
- Windows keeps the choice for the app's program file. An app that updates into a new folder can lose it.
- Apps that run inside the same program, such as WebView2 or Java, can show up as one row and share one speaker.
- The choice is for the whole app. You can't send one Chrome tab to a different speaker from the others.
- An app that is already playing may stay on its old speaker. Windows moves some sound at once and leaves the rest to the app. If the sound stays put, restart the app.
- An app with its own speaker setting may ignore this one.
- An app shows Not connected if its speaker is away. Until it is back, Windows normally plays the app on the default.
- This uses a part of Windows that Microsoft does not document, so an update could break it. If Windows does not have it, the Apps list is not shown.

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
- screens with different scaling
- typing with an input method, such as Japanese
- Narrator
- Windows 10

## Licence

MIT, see [LICENSE](../LICENSE). The icons are from [Solar](https://www.figma.com/community/file/1166831539721848736) (Line Duotone) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
