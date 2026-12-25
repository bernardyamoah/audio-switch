# Audio Switch

A small Mac app to pick the sound output or microphone. Press ⌃⌥O (Control + Option + O) in any app, then Return. It works like Raycast's Set Audio Device extension, without Raycast.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/window-dark.png">
  <img src="docs/window-light.png" width="640" alt="The device window with the speakers highlighted and the headphones in use">
</picture>

Each row shows the volume of that output, and the battery of Bluetooth devices that report one.

It needs macOS 14 or later, and has only been tested on macOS 27. It makes no network requests. While its window is closed it only waits for the hotkey.

On Windows? See [Audio Switch for Windows](windows/README.md).

## Set up

1. Download `Audio-Switch-Mac.zip` from the [latest release](https://github.com/bernardyamoah/audio-switch/releases/latest) and open it.
2. Move Audio Switch to your Applications folder and open it. The window opens.
3. From then on, ⌃⌥O (Control, Option and O) opens and closes the window from any app.

The app is not notarised by Apple, so macOS blocks it the first time. Open System Settings, Privacy & Security, scroll down and press Open Anyway. Do this only if you got it from this repo or built it yourself.

## Use

- Up, Down or Tab moves, Return switches, Esc clears the search or closes.
- The next output is already highlighted, so the hotkey and then Return swaps between two.
- Virtual devices such as BlackHole are listed last.
- Click the menu bar icon to open the window. Right-click it to turn on Open at Login, or to quit.

While it runs, Audio Switch takes ⌃⌥O before other apps. If another app has already claimed it for itself, the bottom bar of the window leaves the shortcut out, and you open it from the icon.

To remove it, turn off Open at Login, quit, and delete the app.

## Build

You need Xcode 16 or later. Quit Audio Switch first if it is running. This checks the app, builds it and puts it in `~/Applications`:

```bash
git clone https://github.com/bernardyamoah/audio-switch.git && cd audio-switch && ./build.sh
```

`./build.sh --zip some-folder` puts it there instead, with the zip for a release. `swift design/icon.swift` draws the icon again.

## Licence

MIT, see [LICENSE](LICENSE). The icons in `Sources/Picker.swift` and the app icon's glyph are from [Solar](https://www.figma.com/community/file/1166831539721848736) (Line Duotone) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Not affiliated with Raycast.
