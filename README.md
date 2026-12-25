# Audio Switch

A small Mac window to pick the sound output or microphone, opened with a hotkey from Tinycast. It works like Raycast's Set Audio Device extension, without Raycast.

It needs Xcode to build. It has only been tested on macOS 27. It makes no network requests and stores nothing.

## Set up

1. Run `./build.sh`. It builds, checks and installs into `~/Library/Application Support/audio-switch`.
2. In Tinycast, open Settings, Commands, and turn custom commands on.
3. Click Import Raycast Scripts and choose this repo's `commands` folder. Keep the folder where it is: Tinycast runs the scripts from there.
4. Give Switch Audio Output a hotkey, such as Control + Option + O. The window lists outputs and microphones, so one hotkey is enough. Switch Audio Input opens the same window, starting on the microphones.

## Use

- Up, Down or Tab moves, Return switches, Esc clears the search or closes.
- The next device is already highlighted, so the hotkey and then Return swaps between two.
- Virtual devices such as BlackHole are listed last.

`audio-switch list` prints the devices, and `audio-switch check` runs the self-check.

## Licence

MIT, see [LICENSE](LICENSE). The icons in `Sources/Picker.swift` are from [Solar](https://www.figma.com/community/file/1166831539721848736) (Line Duotone) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Not affiliated with Raycast or Tinycast.
