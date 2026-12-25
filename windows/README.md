# Audio Switch for Windows

A small window to pick the sound output or microphone, opened with Ctrl + Alt + O. It is one small file with nothing to install. While its window is closed it only waits for the hotkey.

## Run

Download `Audio-Switch-Windows.zip` from the [latest release](https://github.com/bernardyamoah/audio-switch/releases/latest), take `Audio Switch.exe` out of it and start it. The window opens, and a speaker icon appears next to the clock. Windows may hide new icons behind the small arrow there.

Windows may warn you the first time, because the file is not signed. Choose More info, then Run anyway, only if you got it from this repo or built it yourself.

- Up, Down or Tab moves, Return switches, Esc clears the search or closes.
- The first output not in use is already highlighted, so the hotkey and then Return swaps between two.
- Click the icon to open the window. Right-click it to start Audio Switch with Windows, or to quit.
- If you move the file, tick Start with Windows again.

If another program already uses Ctrl + Alt + O, Audio Switch tells you, and you can still open it from the icon. On keyboards where AltGr + O types a letter, such as Polish, Audio Switch takes that key while it runs.

It makes no network requests and keeps no log. The only thing it can save is the Start with Windows setting. To remove it, untick that, quit, and delete the file.

## Build

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cd windows
cargo build --release
```

The file is `target\release\audio-switch.exe`. `cargo test` runs the checks, on a Mac too. `cargo build --release --features demo` builds a version with made-up devices, for screenshots.

## Not tested yet

It was written without a Windows computer. These need a try on a real one:

- switching real devices, which uses a part of Windows that Microsoft does not document
- unplugging a device while the window is open
- screens with different scaling
- typing with an input method, such as Japanese
- Narrator
- Windows 10

## Licence

MIT, see [LICENSE](../LICENSE). The icons are from [Solar](https://www.figma.com/community/file/1166831539721848736) (Line Duotone) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
