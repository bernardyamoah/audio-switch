# Audio Switch

A small Mac window to pick the sound output or microphone, opened with a hotkey from Tinycast. It works like Raycast's Set Audio Device extension, without Raycast.

Each row shows the volume of that output, and the battery of Bluetooth devices that report one.

It needs Xcode to build. It has only been tested on macOS 27. It makes no network requests and stores nothing.

## Set up

![The four setup steps, played one after another](docs/setup.gif)

1. Download it and run the build script. It builds, checks and installs into `~/Library/Application Support/audio-switch`, and prints `ok`.

   ```bash
   git clone https://github.com/bernardyamoah/audio-switch.git && cd audio-switch && ./build.sh
   ```

   <img src="docs/step-1.png" width="560" alt="A terminal with the download and build commands, ending in ok">

2. In Tinycast, open Settings, Commands, and turn on Enable custom commands. Click Import Raycast Scripts, choose this repo's `commands` folder, and confirm. Keep the folder where it is: Tinycast runs the scripts from there.

   <img src="docs/step-2.png" width="560" alt="Tinycast's Commands settings with the commands folder chosen for import">

3. Give Switch Audio Output a hotkey, such as Control + Option + O. The window lists outputs and microphones, so one hotkey is enough. Switch Audio Input opens the same window, starting on the microphones.

   <img src="docs/step-3.png" width="560" alt="Control, Option and O recorded as the hotkey for Switch Audio Output">

4. Press the hotkey, then Return to switch to the highlighted device.

   <img src="docs/step-4.png" width="560" alt="The device window with the speakers highlighted and the headphones in use">

Tinycast's settings are redrawn and simplified here, so yours will look a little different.

## Use

- Up, Down or Tab moves, Return switches, Esc clears the search or closes.
- The next device is already highlighted, so the hotkey and then Return swaps between two.
- Virtual devices such as BlackHole are listed last.

`audio-switch list` prints the devices, and `audio-switch check` runs the self-check.

## Licence

MIT, see [LICENSE](LICENSE). The icons in `Sources/Picker.swift` are from [Solar](https://www.figma.com/community/file/1166831539721848736) (Line Duotone) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Not affiliated with Raycast or Tinycast.
