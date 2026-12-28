# Audio Switch

A small Mac app to pick the sound output or microphone, for the whole Mac or for one app. Press ⌃⌥O (Control + Option + O) in any app, then Return. It works like Raycast's Set Audio Device extension, without Raycast.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/window-dark.png">
  <img src="docs/window-light.png" width="856" alt="The window at the top edge of the screen, in three groups: two outputs with the headphones highlighted and the speakers in use, a microphone, and three apps">
</picture>

The window grows out of the top edge of the screen, or out of the notch. It has three groups: Output, Input and Apps. The card of an output shows its volume. An orange dot and the words In use mark the output and the microphone in use, and the filled card is the one that Return chooses. Bluetooth devices that report their battery show it in percent. With up to three outputs their cards are large. On a screen with a notch the window is always black. Elsewhere it is black or white, like the rest of your Mac. With Reduce Motion on, it only fades.

It needs macOS 14 or later, and has only been tested on macOS 27. It goes online only when you check for updates, which asks GitHub for the newest version and nothing else. While its window is closed it only waits for the hotkey, unless you have given an app its own speaker.

On Windows? See [Audio Switch for Windows](windows/README.md).

## Set up

1. Download `Audio-Switch-Mac.dmg` from the [latest release](https://github.com/bernardyamoah/audio-switch/releases/latest) and open it.
2. Drag Audio Switch onto the Applications folder next to it, then open it from Applications. The window opens.
3. From then on, ⌃⌥O (Control, Option and O) opens and closes the window from any app.

The app is not notarised by Apple, so macOS blocks it the first time. Open System Settings, Privacy & Security, scroll down and press Open Anyway. Do this only if you got it from this repo or built it yourself.

## Use

- The arrow keys or Tab move, Return switches, Esc clears the search or closes. In the Classic look, Up, Down and Tab move, and Esc goes back.
- The next output is already highlighted, so the hotkey and then Return swaps between two.
- Virtual devices such as BlackHole come last among the outputs and among the microphones.
- Click the menu bar icon to open the window. Right-click it to turn on Open at Login, to check for updates, or to quit. Under Design in that menu you can go back to the Classic look, a list in the middle of the screen. The choice counts from the next opening, and New brings the present look back. Settings, in the same menu, has these choices too. If there is a newer version, Check for Updates offers to open its download page. It installs nothing by itself.

**Settings.** Press ⌘, while the window is open, or click the gear at the top. In the Classic look it is the Settings button at the bottom. There you can change the shortcut, Open at Login and the look, check for updates, and see which apps have their own speaker and reset them. Esc goes back.

While it runs, Audio Switch takes its shortcut before other apps, ⌃⌥O unless you change it. If another app has already claimed it for itself, the menu bar icon says so when you point at it. Then open the window with a click on the icon, and choose other keys in Settings.

To remove it, turn off Open at Login, quit, and delete the app. `defaults delete com.bernardyamoah.audio-switch` removes what it saved.

## One app on its own speaker

This part is a beta. Music can go to one speaker while everything else stays on another. It needs macOS 14.2 or later, and does nothing until you use it. Under Apps, the window shows each app that has sound open, even if it is quiet right now, and the speaker it is set to.

1. Play something in the app, open the window, choose the app and press Return.
2. Choose a speaker and press Return. Default makes the app follow the Mac again.
3. The first time, press Continue. Then macOS asks whether Audio Switch may record audio. Choose Allow.

Esc goes back to the first view, and so does the back button, which only the New look has there. Backspace does the same when the search is empty.

**The permission.** macOS has no setting for one app's speaker, so Audio Switch receives that app's sound and plays it on the speaker you chose. macOS calls that recording. The sound is never saved or sent, and only the apps you give a speaker are touched. If you refuse, the app stays where it was. You can change your answer in System Settings, Privacy & Security, Screen & System Audio Recording. If you take it away while an app plays on its speaker, macOS may let that go on until Audio Switch is opened again. The app can also be silent for up to 5 seconds and then go on playing on the Mac's output. Its card says Waiting for sound. After you allow it again, open the window once, or restart Audio Switch.

Updates from this page keep the permission. If it is missing when Audio Switch opens, macOS may ask for it straight away. If you build Audio Switch yourself, macOS asks again after each build. Your choices then say Needs permission and do nothing until you choose the speaker again.

**To undo it,** set the app to Default. Or quit Audio Switch: every app then plays on its usual speaker, and the choices come back when you open it again.

What to know:

- Audio Switch has to be running. It remembers the choice, and uses it whenever the app plays.
- An app shows Not connected if its speaker is away. Until it is back, the app plays on the Mac's output.
- When an app starts to play, or plays again after more than a few seconds of silence, the first moment can come from the Mac's output. Audio Switch can't tell a quiet app from a missing permission, so it never keeps a silent one muted.
- An app that makes only short sounds with long gaps, such as an alert now and then, may play each of them on the Mac's output and never on the speaker you chose.
- The sound arrives a little later than it would without Audio Switch. In one test, with one app on one Bluetooth headset, it was 11.6 ms, on top of the headset's own delay.
- A card says Could not switch if macOS refused the speaker. Turn the speaker off and on, or choose it again.
- The volume keys still change the Mac's output, not the app's speaker.
- The choice is for the whole app. You can't send one browser tab to a different speaker from the others.
- FaceTime, Zoom, Teams, Webex, Slack, Discord, WhatsApp and other call apps are left out. They remove the echo of their own sound, and that breaks when the sound takes another way. A call in a browser has the same problem if you give the browser a speaker, so set it to Default first.
- An app that records the Mac's sound, such as OBS, may hear a routed app twice.
- Outputs made of several devices, such as a Multi-Output Device, can't be chosen for an app.
- Not tested yet: two apps on speakers of their own at once, browsers, a headset while its microphone is in use, AirPlay speakers, and protected video.

## Build

You need Xcode 16 or later. Quit Audio Switch first if it is running. This checks the app, builds it and puts it in `~/Applications`:

```bash
git clone https://github.com/bernardyamoah/audio-switch.git && cd audio-switch && ./build.sh
```

`./build.sh some-folder` puts it there instead. `./build.sh --zip some-folder` also makes the disk image and the zip for a release. It needs [uv](https://docs.astral.sh/uv/), and only works with the certificate the releases are signed with. `Sources/route.c` is in C because it runs on the sound thread, which may not wait for anything. `swift design/icon.swift` draws the icon again. The app's program with `picture some-folder` draws the pictures of the window.

## Licence

MIT, see [LICENSE](LICENSE). The icons in `Sources/Picker.swift` and the app icon's glyph are from [Solar](https://www.figma.com/community/file/1166831539721848736) (Line Duotone) by 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Not affiliated with Raycast.
