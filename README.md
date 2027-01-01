<img src="site/favicon.svg" width="112" alt="The LapControls app icon">

# LapControls

Turn an old phone or tablet into a touch dashboard for your computer.

It shows what's playing, the lyrics, your calendar, the weather and how your computer is doing. It also has keys, sliders and a trackpad that work your computer. It's free, needs no account and collects nothing about you.

Made by **C Aditya Vardhan Reddy**.

<img src="docs/images/home.jpg" width="820" alt="The Home page on a tablet: clock, weather, music with a record, quick switches, memory and disks">

<p>
<img src="docs/images/phone-home.jpg" width="200" alt="Home on a phone">
<img src="docs/images/phone-music.jpg" width="200" alt="Music and lyrics on a phone">
<img src="docs/images/phone-the-mac.jpg" width="200" alt="Computer readings on a phone">
<img src="docs/images/phone-my-home.jpg" width="200" alt="Lights and blinds on a phone">
</p>

All songs, names and numbers in the pictures are made up.

**On this page:** [Why](#why-you-might-want-it) | [Download](#download) | [Set it up](#set-it-up) | [What changed](#what-changed) | [First ten minutes](#your-first-ten-minutes) | [Every tile](#every-tile-and-how-to-use-it) | [Keys and macros](#keys-and-macros) | [Films](#films-and-series) | [Services](#connect-your-services) | [Rules](#rules-things-that-happen-by-themselves) | [Your own data](#your-own-data) | [Get the most from it](#get-the-most-from-it) | [Storage, memory, battery](#storage-memory-and-battery) | [Cable or Wi-Fi](#cable-or-wi-fi) | [Privacy](#privacy) | [What is tested](#what-is-tested-and-what-is-not) | [Help](#if-something-doesnt-work) | [Build it](#build-it-yourself)

## Why you might want it

Many of us have a phone or tablet in a drawer. It's too slow for new games, its battery is tired, or the camera broke. If the screen still works and it runs Android 10 or newer, it can still be useful:

- **Beside your keyboard** it's a music player with lyrics, a volume mixer and a row of keys for the things you do all day.
- **In a call** it has large keys for the microphone, the camera and hanging up.
- **On the sofa** it's a remote for Netflix and YouTube playing on your computer.
- **While you code** it shows builds, pull requests, running containers and whether Claude Code or Codex is waiting for you.
- **On a shelf** it's a clock, a photo frame, a weather station or a switchboard for your lights.
- **By the bed** it shows the time in the dark and fades the music out.

A worn battery matters less here, because the device can stay on its cable. A phone you use every day works too: open LapControls when you want it.

## Download

Every file is on the [Releases page](https://github.com/cadityavardhanr2008/LapControls/releases/latest). You install LapControls on your **computer**. It brings the Android app along and puts it on your device for you.

| Your computer | File | Size | Kind of file |
| --- | --- | --- | --- |
| Mac with Apple silicon (M1 or newer), macOS 12+ | [LapControls_mac.zip](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_mac.zip) | 21 MB | App in a zip |
| Windows, Intel or AMD | [LapControls_0.1.0_x64_setup.exe](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_0.1.0_x64_setup.exe) | 20 MB | Installer |
| Windows, Intel or AMD | [LapControls_0.1.0_x64.zip](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_0.1.0_x64.zip) | 21 MB | Runs without installing |
| Windows on ARM | [LapControls_0.1.0_arm64_setup.exe](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_0.1.0_arm64_setup.exe) | 20 MB | Installer |
| Windows on ARM | [LapControls_0.1.0_arm64.zip](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_0.1.0_arm64.zip) | 21 MB | Runs without installing |
| Linux | No download at the moment. You can [build it yourself](docs/building.md). | | |

| Your phone or tablet | What to do | Size |
| --- | --- | --- |
| Android 10 or newer | Nothing to download. The computer installs the app. You can also take [LapControls.apk](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls.apk) yourself. Without a computer it shows a demo. | 8.5 MB |
| iPhone, iPad, anything with a modern browser | No app. Scan the code on your computer and your pages open in the browser. | 0 |

The volume of each program, the equalizer, the moving bars and listening on the device need macOS 14.2 or newer.

This is version 0.1.0, an early one. Your computer will warn you, because the app isn't signed with a paid certificate from Apple or Microsoft yet. Only go past that warning if you took the file from this page.

## Set it up

### 1. Install it on your computer

**Mac**

You need a Mac with an M1 chip or newer. To check, open the Apple menu and choose About This Mac. If it says Intel, this file won't run.

1. Download [LapControls_mac.zip](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_mac.zip) and double-click it.
2. Drag **LapControls** into your Applications folder and open it from there.
3. macOS says "LapControls" Not Opened. That's expected: I haven't paid for Apple's developer program, so Apple hasn't checked the app. Press **Done**, not "Move to Bin".
4. Open System Settings, then **Privacy & Security**. Scroll down to Security and press **Open Anyway** beside LapControls. Confirm with your password and press Open. macOS asks this only once.
5. Press **Set everything up** in the window and answer the questions one after the other. You can skip any of them; only the tiles that need it will miss it.

It lives in the menu bar. ⌘W only closes the window and your device stays connected. ⌘Q quits LapControls, and then the device has nothing to talk to.

**Windows**

1. Download the setup file. Most computers need [LapControls_0.1.0_x64_setup.exe](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_0.1.0_x64_setup.exe); the ones with an ARM chip need the [ARM file](https://github.com/cadityavardhanr2008/LapControls/releases/latest/download/LapControls_0.1.0_arm64_setup.exe).
2. Open it. If SmartScreen warns you, choose "More info", then "Run anyway".
3. Click through the installer. It installs for you only and needs no administrator. If it says that WebView2 is missing, let it open Microsoft's page and install that too. It's free and draws the settings window.
4. Open LapControls from the Start menu.

The `.zip` runs without installing: unpack it and start `LapControls.exe` in the folder.

Nobody has tried this on a real Windows computer yet. If you do, please tell me how it went in an [issue](https://github.com/cadityavardhanr2008/LapControls/issues).

**Linux**

I took the Linux files down, because the Android app inside them was the old one that Google Play Protect blocks. New ones will come. Until then you can [build it yourself](docs/building.md). On Wayland the system asks once whether it may control the computer and show its screen.

On every system LapControls then opens by itself when you log in, without its window. To stop that, switch off **Open when I log in** under Devices. macOS tells you once that it was added to your login items.

### 2. Connect your phone or tablet

There are two ways. Both take a few minutes and only the first time.

**With a cable (Android).** Android has to allow it first:

1. On the device open Settings, then About phone or About tablet.
2. Tap "Build number" seven times. If you can't find it, search the settings for it. Some devices call it "OS version" or keep it under "Software information".
3. Go back, open Developer options and switch on **USB debugging**. If there is a switch called "Install via USB", switch that on too.
4. Plug the device in and tap **Allow** on its screen.
5. In LapControls, open **Devices** and press **Install** beside it.

After that it connects by itself whenever you plug it in, and it gets newer versions by itself too. If your computer lacks `adb`, Google's small tool for talking to Android, LapControls offers to fetch it. To unplug the cable and stay connected, switch on **Connect over Wi-Fi** under Devices.

**With Wi-Fi (any device).** Both have to be in the same Wi-Fi:

1. Press **Show the code** under Devices.
2. Point the device's camera at it and tap the link.
3. On Android tap "Open LapControls". If the app isn't there yet, the page gets it from your computer and shows how to install it. The app asks once whether to connect.
4. On an iPhone or iPad your pages open in Safari. Tap Share, then "Add to Home Screen", and it looks like an app. To keep the screen on, choose Never under Settings, Display & Brightness, Auto-Lock.

Whoever scans the code can use your pages, so show it only to your own devices, in a Wi-Fi you trust.

<img src="site/shots/devices.png" width="700" alt="The page Devices with a code to scan">

### 3. Update from an older version

LapControls doesn't update itself on the computer yet, so you do it by hand:

- **Mac:** quit LapControls from its menu bar icon, download the new zip, drag the app into Applications and choose Replace.
- **Windows:** run the new setup file. It closes the old version and puts the new one in its place.

Your pages and settings stay, because they aren't kept inside the app. The Android app follows by itself the next time the device connects. If Play Protect blocked the first one on your device, press **Install** beside the device under Devices.

## What changed

**1 January 2027, in the evening.** The number is still 0.1.0. If you got your file earlier than that, download it again.

- **Google Play Protect blocked the Android app.** It could count your unread notifications, and Google stops many apps from outside the Play Store that ask for that. I took it out. Play Protect may still ask whether you want to install an app it doesn't know. The tile "Apps of this device" still opens your apps, but it no longer shows how many new things are waiting.
- **The Mac app kept too much memory.** macOS held on to the settings window after you closed it, several hundred MB, until you quit. Now that memory comes back a minute after you close the window.
- **It opens by itself when you log in.** The window stays away. You can switch this off under Devices.
- **App icons went missing** if the computer was locked or busy at the wrong moment. Now the panel asks for them again.
- **Lyrics and the song's time** jumped to the wrong place if the player ignored a jump. Now they go back to where the song really is.
- **The help for a device that doesn't show up** named two models. Now it has steps that fit any Android phone or tablet.
- **The Mac zip** put extra files into the app in some unpacking programs, which could break it. It's packed in a cleaner way now.

## Your first ten minutes

1. Press **Add a page** and choose one, for example Music. There are [51 ready-made pages](docs/pages.md).
2. It appears in the preview with your own data. Click a tile to change it, drag it to move it, drag its corner to resize it.
3. Press **Save**. Now it's on your device. Until then only the preview changes, and Undo takes back every step.
4. On the device, swipe to turn the page. Hold the dots at the bottom to see all pages at once.

<img src="site/shots/editor.png" width="820" alt="The editor: pages on the left, the preview in the middle, tiles to add on the right">

| Where in the window | What you do there |
| --- | --- |
| **Sets** | A set is a group of pages with its own look. Make one for the desk and one for the sofa. |
| **Pages** | Add, name, sort, hide or empty pages. |
| **Add** | Find a tile and click it, or drag it to its place. |
| **Tile** | The chosen tile's settings, name, font and look. Copy it here, whole or only its settings. |
| **Page** | Icon, background, and when to go back to the first page. |
| **Look** | Background, colours, 14 kinds of fonts or your own, and how strong the glass is, for all pages. |
| **Devices** | Connect, forget, and choose which set a device shows. |
| **Music** | Lyrics: online, from your own `.lrc` files or your own server. |
| **Connections** | Spotify, Home Assistant, GitHub, OBS, webhooks, MQTT, Claude Code and Codex. |
| **Share** | Save a set as a file, or add one from a friend. Passwords, places and commands are left out. |
| **Rules** | Things that happen by themselves. |
| **Permissions** | What the system allows, and a button for each. |

## Every tile and how to use it

There are 110 kinds of tiles in 12 groups. Many come in several ready-made forms. Open a group to see what each one does.

<p>
<img src="docs/images/music.jpg" width="405" alt="Music and lyrics">
<img src="docs/images/sound-desk.jpg" width="405" alt="Mixer, equalizer and speakers">
<img src="docs/images/the-mac.jpg" width="405" alt="Processor, graphics, memory and processes">
<img src="docs/images/good-morning.jpg" width="405" alt="Clock, weather, checklist and water">
</p>

<details>
<summary><b>Sound</b> (15 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Music strip** | One low row: previous, play, next, where the song is, and the volume | Put it at the bottom of any page, so the music is always one tap away. |
| **Music** | What is playing, with its cover, controls and volume | Tap play, skip, or drag the line to move in the song. In its settings choose the look: the cover, a record that slides out, or a whole record player with an arm you can lift. |
| **Lyrics** | The words, moving with the song. Tap a line to hear the song from there | Switch on “Find lyrics online” under Music once. Then tap a line to jump there. Choose colours, glow and how the lines move; you can also show them a few seconds early to sing along. |
| **Mixer** | A volume for each program that plays, next to the Mac’s own | Drag a fader to make the game quieter and the call louder. Needs the sound permission. |
| **Equalizer** | Ten bands for everything the Mac plays, with ready-made curves | Tap a curve such as Bass or Voice, then fine-tune the ten bands. Good for small speakers. |
| **Quieter while someone talks** | Turns the music down while a call or another program is heard | Pick the program that goes first, such as Zoom, and how loud the rest may stay. |
| **Speakers and microphones** | Choose where the Mac plays and what it hears with, and how loud each is | Tap headphones, speakers or a TV to move the sound there. No menu on the computer needed. |
| **Microphone** | One big key that mutes the Mac’s microphone everywhere, or opens it only while you hold it<br>Ready-made: Push to talk | One tap mutes you in every app at once. Switch it to push to talk for gaming. |
| **Spectrum** | The sound of the Mac as moving bars, a wave or a ring<br>Ready-made: Sound ring, Sound wave | Choose bars, a wave or a ring, and your own colours. Turns an old tablet into a visualizer. |
| **Listen here** | Hear the Mac’s sound on this device, through its speaker or your headphones | Plug headphones into the phone and hear the computer from the next room. |
| **Radio** | Internet radio, played by the Mac or by this device | Search a station in its settings, then tap it. Choose whether the computer or the device plays it. |
| **Sleep timer** | The music gets quieter and stops by itself, for falling asleep | Tap 15, 30, 45 or 60 minutes. The music fades out by itself. |
| **Watching** | A remote for films, series and YouTube on your Mac: 10 seconds back or on, play, next, and the episodes or the playlist<br>Ready-made: YouTube, Film remote | Use the ready-made page Binge watching and follow the steps under “Films and series” below. Then you never leave the sofa. |
| **OBS Studio** | Scenes, sound, streaming and recording in OBS<br>Ready-made: OBS scenes | Switch on OBS’s WebSocket server and enter its password under Connections. Then change scenes with one tap while you stream. |
| **Spotify** | Your playlists, what comes next, the songs you like, where it plays, and search. Needs Spotify Premium<br>Ready-made: Spotify queue, Spotify devices, Spotify search | Sign in under Connections for playlists, the queue, liked songs and search. Playing and pausing work without it. |

</details>

<details>
<summary><b>Time</b> (13 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Clock** | The time, large enough to read from across the desk<br>Ready-made: Analog clock, Clock in words | Choose digits, hands or words, seconds, thickness and time zone. A tablet that only shows this is a fine desk clock. |
| **World clocks** | What time it is elsewhere | Write one city per line, such as London=Europe/London. Handy before you call someone abroad. |
| **Calendar** | The month at a glance. Tap the arrows for others | Tap the arrows for other months. Week numbers are a switch. |
| **Time passing** | How much of the day, week, month and year is over | Bars for the day, week, month and year. A quiet nudge to start. |
| **Countdown** | The days until something you look forward to | Set a date and a name, such as an exam or a trip. It can repeat every year. |
| **Timer** | A countdown in one tap. It keeps counting if the screen goes off | Tap a length to start. Choose your own three lengths and the sound. |
| **Focus timer** | Work and breaks in turn, in lengths you choose | Press start, work until it rings, take the break. Set your own lengths, or a whole order such as 50, 10, 50, 30. |
| **Focus history** | How long you focused on each of the last days | Fills by itself from the focus timer, so you see which days went well. |
| **Stopwatch** | Counts up, with laps | Start, lap, stop. |
| **Meeting timer** | How long this meeting has been going, and when it runs over | Set the planned minutes. It warns you when the meeting runs over. |
| **Next alarm** | When this device will ring next | Shows the alarm you set in the phone’s own clock app. |
| **Prayer times** | Today’s five prayers, worked out on the device itself | Choose your place and the method your mosque uses. Works without internet. |
| **Agenda** | What is next in your Google, iCloud or Outlook calendar | Paste the private calendar link (iCal) from Google, iCloud or Outlook into its settings. |

</details>

<details>
<summary><b>Weather and sky</b> (6 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Weather** | What it is like outside right now | Type your town once. It counts for every weather tile. |
| **Forecast** | The next seven days<br>Ready-made: Next hours | Choose seven days, or hour by hour with the chance of rain. |
| **Air quality** | How clean the air is, with fine dust, ozone and UV | Read it before a run, or if you have asthma. |
| **Rain radar** | Where it rained in the last two hours, and where it is heading | Shows the last two hours moving, so you see whether to wait five minutes. |
| **Sun** | Where the sun is now, and when it rises and sets | Good for photos at golden hour. |
| **Moon** | Its shape tonight, and the next full moon | For the balcony, and for the date of the next full moon. |

</details>

<details>
<summary><b>Everyday</b> (17 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Stack** | Up to 12 tiles in one place. Swipe up or down, or let it turn by itself | Drop up to 12 tiles in one place. Swipe inside it, or let it turn. The one with news comes first. |
| **Page buttons** | A button for each page, to jump there in one tap | A row of buttons that jump straight to a page. |
| **Title** | A line of large text, to give a page a heading | Heads a page, such as “Kitchen” or “Stream”. |
| **Note** | A few words you want to keep seeing | Write it on the computer, or allow writing on the device too. |
| **Checklist** | Things to do, ticked with a tap. It can start fresh every day and count your streaks | Write one task per line. With “Start fresh every day” it becomes a habit list with streaks. |
| **Counter** | Counts whatever you like, up or down | Count reps, pages or cups. It can go back to zero every day. |
| **Water** | How much you drank today, with a reminder | Tap the glass each time you drink. It reminds you if you forget. |
| **Quote** | A thought that changes now and then, from classics or your own list | Use the built-in ones, or paste your own list. |
| **Breathe** | A circle to breathe along with | Choose a rhythm and follow the circle for a minute. |
| **Pet** | A small creature that dances to music, sweats when the Mac is busy and naps when it is quiet | Just for fun. It dances when music plays and sweats when the computer works hard. |
| **Image** | A picture from the web, loaded again as often as you like | Paste the address of a picture, such as a public webcam. It reloads as often as you say. |
| **Photo frame** | Your photos from a folder on the Mac, one after the other | Choose a folder. An old tablet becomes a photo frame. |
| **Web page** | Any web page that allows it, live in a tile. The device loads it itself | Paste an address, such as a bus timetable. Some sites forbid being shown inside others. |
| **Controls of this device** | Always-on display, brightness, volume, light and rotation of the phone or tablet | Swipe to the last page. Keep the screen always on, dim it, or use the flashlight. |
| **This device’s battery** | How full the phone or tablet is, and whether it is charging | So you notice in time that the tablet is running low. |
| **Apps of this device** | Opens the apps of the phone or tablet | Opens the device’s own apps. |
| **Immich photos** | Photos from your own Immich server, one after the other | Enter your server’s address and key, and pick an album. |

</details>

<details>
<summary><b>Computer</b> (15 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **A reading** | Any number the Mac can measure, as a ring, number, bar or chart<br>Ready-made: Processor over time, Graphics, Graphics memory, One core, Waiting work, Chip temperature, A sensor, Fan, Power use, Memory over time, Swapped memory, Disk activity, Ping, Lost packets, On since | The most flexible tile: choose any reading, then ring, number, bar or chart. |
| **Chart** | Up to four readings over time in one picture | Pick up to four readings and compare them over time. |
| **Memory** | How much of the Mac’s memory is in use | If it stays near 100 %, close some programs. |
| **Storage** | How much room is left on a disk | Choose which disk it watches. |
| **Network** | How fast the Mac is downloading and uploading | See at once whether a download runs or the internet is slow. |
| **Memory and disks** | Memory, swapped memory and every disk with a bar | The quickest overview of memory and all disks. |
| **Processor in detail** | Every core, the temperature, the waiting work and how long the Mac has been on | Every core as a bar. Shows whether one program blocks a core. |
| **Graphics in detail** | How busy the graphics are, their memory and temperature | Watch it while gaming, editing or running AI models. |
| **Processes** | What keeps the Mac busy or fills its memory | Find what makes the fan loud. If you allow it, you can end a program from here. |
| **Battery** | How full the Mac is and how long that lasts | Shows percent and the time that is left. |
| **Battery care** | Says when to plug in and when to unplug, so that the battery lasts for years | Set for example 40 and 80 percent. It tells you when to plug in and unplug. |
| **All batteries** | The Mac, its keyboard, mouse and headphones, this device and every Android phone on a cable | Keyboard, mouse, headphones and phones in one list, before one dies in a meeting. |
| **Bluetooth** | Your Bluetooth devices, their batteries and a switch. A tap connects or disconnects | Tap your headphones to connect them. Switching off needs a second tap. |
| **Wi-Fi** | Your saved networks, how good the connection is, and a switch. A tap connects or disconnects | Tap a saved network to join it. |
| **Bluetooth and Wi-Fi** | Your saved Bluetooth devices with their batteries and your saved networks in one tile. A tap connects or disconnects | Both lists together, to save space. |

</details>

<details>
<summary><b>Apps</b> (9 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **All apps** | Every app on the Mac, opened with a tap | Search or tap an icon to open an app on the computer. |
| **Running apps** | The apps that are open. A tap brings one to the front | Tap to bring an app to the front. Holding can quit it, if you switch that on. |
| **Time per app** | How long each app was in front today, and the last seven days | An honest look at where the day went. It keeps seven days, only on your computer. |
| **Clipboard** | What was copied last. A tap copies it again | Tap an older entry to copy it again. The text can stay hidden until you tap. |
| **Call** | Answer, hang up, and switch the microphone and the camera, in FaceTime, Zoom, Teams, WhatsApp, Meet and others | Opens by itself when a call comes. Answer, mute or hang up without looking for the window. |
| **On air** | Lights up while an app uses the microphone or the camera | Stand it at the door, so your family sees that you’re in a call. |
| **Docker** | Containers of Docker or Podman, and whether they run | See what runs, and start or stop it if you allow that. |
| **A command’s output** | Runs a command of yours now and then and shows what it prints | Write a command, such as `uptime`, and how often it runs. |
| **Games** | Your games from Steam and the App Store with their covers | Tap a cover to start the game. |

</details>

<details>
<summary><b>Keys</b> (6 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Keys** | Keys that do what you want: open, press, type, run, or several things in a row<br>Ready-made: One big key, Window keys, Desktops, Meeting keys, Presentation, Editing keys, Text snippets, Power keys, Mac switches, Soundboard, Music keys, Sound scenes, Focus macro, MQTT keys, Websites | See “Keys and macros” below. Start with a ready-made set and change it. |
| **Slider** | The Mac’s volume, brightness, microphone or balance as one big slider or dial<br>Ready-made: Brightness, Volume dial | Choose what it moves: volume, brightness, microphone, balance or one program. |
| **Trackpad** | Moves the Mac’s pointer. Tap, tap with two fingers, scroll, and hold to drag | One finger moves, two scroll, two-finger tap is a right click, three fingers switch desktops. |
| **Number pad** | The number keys a laptop doesn’t have | For spreadsheets on a laptop without one. |
| **Typing** | Type or dictate on this device, and it appears on the Mac | Type a long text on the tablet’s keyboard, or dictate it with the microphone key. |
| **Mac screen** | See your Mac’s screen here and work it with your fingers | See the computer’s screen and use it with your fingers, or make the device one more screen. |

</details>

<details>
<summary><b>Connections</b> (10 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **A value from elsewhere** | Anything another program, a sensor or your home sends, as a number, ring, chart, list or words<br>Ready-made: MQTT sensor, Sensor of your home, List from a webhook, Text from a webhook | See “Your own data” below. A script sends a number, and it appears here. |
| **Things of your home** | Lights, blinds, heating, locks and sensors from Home Assistant, to tap or to slide<br>Ready-made: Dimmers and blinds | Connect Home Assistant, then choose your lights, blinds, heating and locks. |
| **Ask your home** | Tell Home Assistant what to do in plain words, typed or with the microphone of your keyboard | Type or say “Turn off the lights in the kitchen”. |
| **Websites** | Whether websites and servers answer, and how fast | Write one address per line. It can ring when one stops answering. |
| **FRITZ!Box** | How much your FRITZ!Box sends and receives, and how long it has been online | Enter the address of your FRITZ!Box. |
| **Home server** | TrueNAS, Unraid or Proxmox: its storage, its disks and what runs on it | Enter address and key of TrueNAS, Unraid or Proxmox. |
| **3D printer** | How far a print is, how long it still takes and how hot it is. For Klipper with Moonraker, and OctoPrint | See progress and heat from your desk, and pause a bad print. |
| **Lamps** | Elgato key lights and Philips Hue lamps, directly. With Home Assistant, use “My home” instead | Enter the lamp’s or bridge’s address to switch and dim it directly. |
| **Film server** | What is being watched on your Jellyfin or Plex server | See who watches what, and pause it if you allow that. |
| **Cameras** | Still pictures from cameras in your home, renewed every few seconds | Paste the address of the still picture of each camera. |

</details>

<details>
<summary><b>AI</b> (5 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **AI sessions** | Every open session of Claude Code, Codex and OpenCode: whether it works or waits for you, its model, tokens and how full its memory is | No setup. See which session works, which is done and which waits for you. |
| **AI tokens** | How many tokens Claude Code, Codex and OpenCode used, over time or by model<br>Ready-made: Tokens by model, Tokens this month | By hour, by model or for 30 days. |
| **Answer Claude and Codex** | When Claude Code or Codex asks for permission or has a question, answer it here. Switch it on under Connections, on the left | Switch on “Allow and refuse from the device” under Connections. Then approve a command from the sofa. |
| **AI limits** | How much of your Claude and Codex plan is used up, when it starts again, and whether it will last<br>Ready-made: AI limits as rings | Tells you early whether your plan will last until it renews. |
| **Models on llama-swap** | Which of your own language models are loaded, and a key to free their memory | Enter the address of llama-swap. Unload a model to get memory back. |

</details>

<details>
<summary><b>Code</b> (5 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Development servers** | What listens on your Mac, with its project and port. A tap opens it in your browser | Forgot which port? Tap the project and it opens in your browser. |
| **Services** | Services of Homebrew and of your Mac, such as a database, to start and to stop | Start and stop a database without the terminal. |
| **Build and test** | Your own commands with a button each: whether they worked, how long they took and what they said | Add your build and test commands. One tap runs them and shows the result. |
| **GitHub** | Pull requests that wait for your review<br>Ready-made: my pull requests, failed checks, notifications, workflow runs, contributions, stars, my issues | Enter a read-only token under Connections, then choose reviews, checks, issues or contributions. |
| **Gitea** | Pull requests, issues and news from your own Gitea or Forgejo | The same for your own Gitea or Forgejo server. |

</details>

<details>
<summary><b>News and money</b> (4 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Markets** | Prices of shares, indexes, crypto and currencies, with how they moved. Only to look at<br>Ready-made: Crypto, Indian shares | Write symbols such as AAPL, BTC-USD or ^NSEI, one per line. |
| **Exchange rates** | What your money is worth in other currencies, from the European Central Bank | Choose your currency and the ones you compare. |
| **Hacker News** | What programmers read right now. A tap opens it on your Mac | Tap a headline to open it on the computer or on the device. |
| **News feeds** | The latest from newspapers, blogs and podcasts you follow. A tap opens it on your Mac | Paste feed addresses, or import a list (OPML) from another reader. |

</details>

<details>
<summary><b>People and tasks</b> (5 tiles)</summary>

| Tile | What it does | How to use it |
| --- | --- | --- |
| **Mail** | New mail that you haven’t read: who wrote and what about. It stays unread | Needs an app password from your mail provider. Reading here doesn’t mark mail as read. |
| **Slack** | The latest messages to you, or in one channel | Enter a Slack token. You can write back if you allow it. |
| **Discord channel** | What is written in a channel of your own server, and a line to write back | Needs a bot of your own on that server. |
| **Steam friends** | Who of your friends is online, and what they play | Enter your Steam web key and number. |
| **Task board** | Cards from Trello, or what is assigned to you in Jira and Linear | Trello cards can be moved to the next list from the device; Jira and Linear show what is assigned to you. |

</details>

## Keys and macros

<img src="docs/images/computer-controls.jpg" width="700" alt="Keys for switches, windows and power">

Add the tile **Keys** and start with one of its 15 ready-made sets: window keys, meeting keys, presentation, editing, text snippets, power, soundboard and more. Then click a key to change it.

A key can be a button, a switch, a key you hold down, a slider, a folder with more keys, or one that does the next thing with each tap. It can do something else when you hold it or tap it twice. It can appear only while a certain program is in front, and ask for a second tap before something risky.

One key can do these things, alone or one after the other:

- **Programs and files:** open or quit a program, open a file, folder or website, press keys, type text, run a command, run an Apple Shortcut
- **Sound:** play, pause or skip, set the volume of the computer or of one program, choose speakers and microphone, mute, play a sound, stop the music later
- **Computer:** brightness, dark mode, Night Shift, Do Not Disturb, place the window, lock, sleep, restart, shut down, wake another computer
- **The device:** turn to a page, change the set, show or say a message, night screen
- **Other things:** Home Assistant, MQTT, a web address, MIDI, OSC
- **Order:** wait, repeat, or do something only if a condition is true

**Try this:** make a key "Start work" with four steps: open your notes, place the window left, set the volume to 30 %, play music. That's one tap instead of a minute.

## Films and series

<img src="site/shots/binge.png" width="700" alt="A film remote with the episodes of a series">

Pause, jump 10 seconds, pick an episode or switch on subtitles from the sofa. It knows Netflix, YouTube, JioHotstar, Prime Video, Disney+ and about 80 more sites.

1. Add the page **Binge watching** and click its big tile.
2. Switch on "Find episodes and details online", "Find what is on in my browser" and "Move the video inside its page". Press Save.
3. Allow it in your browser:
   - **Safari:** Settings, Advanced, "Show features for web developers". Then Develop, Developer Settings, "Allow JavaScript from Apple Events".
   - **Chrome, Edge, Brave or Vivaldi on a Mac:** View, Developer, "Allow JavaScript from Apple Events".
   - **Windows and Linux:** open Permissions in LapControls, press **Make the add-on**, then load that folder under `chrome://extensions` with Developer mode on.
4. Play something. On a Mac, allow LapControls to control the browser when macOS asks.

While "Allow JavaScript from Apple Events" is on, any program you let control the browser can act in your pages, not only LapControls. Switch it off again if you don't use this.

## Use the computer from the device

<img src="docs/images/mac-screen.jpg" width="700" alt="The computer's screen on a tablet">

- **Trackpad:** one finger moves, two scroll, a tap with two fingers is a right click, three fingers change the desktop.
- **Typing and number pad:** type or dictate on the device and it appears on the computer.
- **Mac screen:** see the computer's screen and use it with your fingers. Choose sharpness and speed in the tile.
- **One more screen:** the same tile can make the device an extra screen, from 1280 × 720 to 2560 × 1600. Press Start, then drag a window over. This doesn't work on Windows, which needs a driver for it, and it's the least tested part.

## Connect your services

All of this is optional. Keys and passwords stay on your computer and go only to the service they belong to. Everything is under **Connections**.

| Service | How to connect it |
| --- | --- |
| **Lyrics** | Under Music, switch on "Find lyrics online". The song's title, artist, album and length then go to lrclib.net. |
| **Spotify** | Playing and lyrics work right away. For playlists, queue and search you need Premium: press "Open Spotify's page", make an app there, add the redirect URI that LapControls shows, tick "Web API", add yourself under User Management, and copy the client ID back. |
| **Home Assistant** | In your profile there, under Security, make a long-lived access token. Enter it with the address. Then add the page My home. |
| **GitHub** | Make a personal access token that may only read, and enter it. Then add the page GitHub. |
| **OBS Studio** | Tools, WebSocket Server Settings, switch the server on and copy its password. Then add the page Streaming. |
| **Claude Code, Codex** | Sessions and tokens show without setup. To answer from the device, switch on "Allow and refuse from the device". In Codex type `/hooks` once and trust it. |
| **Calendar** | Paste your private calendar link into the Agenda tile. |
| **Mail** | Enter server, address and an app password in the Mail tile. |
| **Slack, Discord, Steam, Trello, Jira, Linear, Gitea** | Make a key or token on that service's page and enter it in the tile. |
| **TrueNAS, Unraid, Proxmox, Docker, FRITZ!Box, 3D printers, Hue, Elgato, Jellyfin, Plex, Immich, cameras** | Enter the address, and the key if there is one, in the tile. |

## Rules: things that happen by themselves

A rule says: when this happens, do that. Seven are ready-made. Add one under Rules, change it, and press "Try its steps now".

- **Lights out at night:** the screen goes dark between two times.
- **In a call:** pauses the music while the camera is on, and plays it again afterwards.
- **Page for a program:** shows a page while a program is in front.
- **Battery is low:** tells you below 15 percent.
- **Working hard:** tells you when the processor is above 90 percent for a minute.
- **Doorbell:** rings on your devices when a webhook is called.
- **Good night, Mac:** switches a light off when the computer is locked.

A rule can watch programs, the time and day, music, the microphone, the camera, calls, the battery, any reading, Home Assistant, MQTT and webhooks. It can do everything a key can.

## Your own data

Any script can put a number on a tile or a message on your device. Switch on **Webhooks** under Connections, copy the key, and add the tile "A value from elsewhere".

```bash
curl -H "Authorization: Bearer YOUR_KEY" -d 42 http://127.0.0.1:8799/value/visitors
curl -H "Authorization: Bearer YOUR_KEY" -H "Content-Type: application/json" \
  -d '{"text": "Dinner!", "ring": true}' http://127.0.0.1:8799/note
```

The tile can show it as a number, ring, chart, list or text, and turn red above or below a limit. MQTT topics work the same way.

## Look, screen care and night

- **Background:** graphite, the colours of the song, your computer's wallpaper, your own colours or a picture.
- **Glass:** one bar makes the whole effect weaker or stronger. At 0 the tiles are flat, which suits slow devices.
- **Fonts:** one for everything, or one each for clocks, lyrics and single tiles. You can add your own file.
- **Always-on display:** a large, dim clock while you don't use the device.
- **Dimming and night screen:** after a while, between two times, or while the computer is locked.
- **Burn-in care:** everything moves a little now and then, so nothing stays burnt into the screen.
- **Easier to see:** larger text, high contrast (also for e-ink screens), less movement.
- **Locked together:** while your computer is locked, the devices show only the clock and calls, and touching them does nothing.
- **Turning pages:** by swipe, dots, the volume keys, by time, or back to the first page after a while.
- **The last page** has the device's own controls: always-on display, brightness, volume, flashlight and rotation.

## Easy to miss

- **Music:** the record comes in eight kinds of vinyl, and on the player you can lift the arm and set it down elsewhere in the song. The moving bars have six shapes.
- **Lyrics:** Hindi songs can be written in Telugu letters, and other songs in English letters. Words can fill, light up, fly in or hop. A tap on a line plays from there.
- **Calls:** call controls open by themselves when a call comes in. You can switch that off under Look, or make your own page for calls.
- **Links:** a tapped headline can open on the computer, on the device, or ask you each time.
- **Copying:** a tile can go to any page of any set with everything you changed, or only its settings go to another tile of the same kind.
- **Tiles that hide:** lyrics, alarms and calls can disappear while they have nothing to show, and their neighbours grow.
- **Soundboard:** plays on one output or on several at the same time.
- **Icons:** when you change an app's icon on the computer, the devices follow.
- **Fonts:** 14 kinds, including Indian scripts. Lyrics can get another font with each song.
- **Shortcuts in the settings window:** Undo and Redo work until you press Save, and unsaved changes survive a restart.

## Get the most from it

1. **Give the device one job first.** Music beside the keyboard, or the clock by the bed. Add more later.
2. **Leave it on a cable at the desk.** It's faster, and the battery can't run out.
3. **Use sets.** One for work, one for the evening. Hold the dots to change between them, or let a key do it.
4. **Let rules turn the pages.** Your editor in front shows Coding, a call shows Meetings.
5. **Stack what you look at rarely.** Twelve tiles fit in the place of one, and the one with news comes first.
6. **Put things you do often on one key.** If you do the same four clicks every morning, make a macro.
7. **On an old device, turn the glass down** to 0 under Look and avoid pages with a lot of movement.
8. **Share a set** with a friend, or keep the file as a backup.
9. **Use two devices.** Each can show its own set at the same time.

## Storage, memory and battery

Measured on 1 January 2027 with version 0.1.0, on a MacBook Pro with M4 Pro and macOS 27.3. The tablet runs Android 14 with a 2880 × 1800 screen at 144 Hz, the phone runs Android 17. These are single measurements on my own devices, so yours will differ.

**Storage**

| Where | Size |
| --- | --- |
| Mac app, installed (the Android app is inside it) | 26 MB |
| Its settings on my Mac, with pictures | 1.7 MB |
| Android app, installed | 8.5 MB |
| Its data and cache on the tablet | 16 MB |

**Memory**

| Where | In use |
| --- | --- |
| Mac app, window open (macOS draws the live preview) | about 690 MB |
| Mac app, a minute after you close the window | about 80 MB |
| Its helpers for music and for the cable | 12 MB |
| Tablet, app and page together (144 Hz, high resolution) | about 455 MB |

**Processor**

| Where | In use |
| --- | --- |
| Mac, over 28 minutes with devices connected | 2.2 % of one core |
| Tablet, page with movement (drawn 144 times a second) | about 1.6 of its 8 cores |
| Tablet, a page where nothing moves | draws nothing new, so close to nothing |

**Battery**

- Android's own estimate for the phone: LapControls used 28 mAh in 59 minutes on screen. That's about 0.6 % of its 5,000 mAh battery. The estimate leaves out the screen itself, and the screen is usually what uses the most.
- On the cable, the phone went from 74 % to 87 % in 29 minutes with LapControls running, so a laptop's USB port charges it faster than LapControls uses it.
- I haven't yet measured how long a tablet lasts without a cable. If you do, please tell me in an issue.

To use less on the computer, close the settings window when you're done with it. On the device: a dim screen, a page without moving bars or a turning record, and the glass turned down.

## Cable or Wi-Fi

I sent 300 small messages there and back between the Mac and the tablet, then 26 MB in both directions at once. The Wi-Fi was a good one: 5 GHz, close to the router. This measures the way itself, not LapControls.

| | USB cable | Wi-Fi |
| --- | --- | --- |
| Usual time there and back | 1.9 ms | 6.7 ms |
| 95 of 100 were faster than | 3.0 ms | 84 ms |
| Slowest | 6.9 ms | 101 ms |
| 26 MB each way took | 1.3 s | 2.5 s |
| Charges the device | yes | no |
| Works without Wi-Fi | yes | no |
| Works with iPhone and iPad | no | yes |
| You can walk around | no | yes |
| Encrypted | yes, TLS 1.3 | yes, TLS 1.3 in the Android app, ChaCha20-Poly1305 in a browser |

**My advice:** use the cable at a desk, for the trackpad, the computer's screen and for old batteries. Use Wi-Fi for the sofa, the shelf and iPhones. Wi-Fi is quick most of the time, but now and then you may feel a short delay.

## Privacy

LapControls has no account, no ads and no tracking. Nothing is collected.

- A tile reads what it shows, while it shows it, and it goes only to your own devices.
- Passwords and keys stay on your computer.
- Only tiles that need the internet use it, and only for what they need. Weather asks Open-Meteo for your town, lyrics ask lrclib.net for the song.
- AI tiles read times, counts, models and titles, never what was said.
- The computer listens on your Wi-Fi only while "Connect over Wi-Fi" is on. Without a key nobody gets in, and **Forget** makes a device's key useless.
- The first page and the app reach a device over plain Wi-Fi before the encryption starts, so scan the code only in a network you trust.

On a Mac it asks for these, and you can say no to any: Accessibility (keys, typing, trackpad, windows, calls), Bluetooth, Automation (power keys, films in the browser), Screen & System Audio Recording (volume of each program, equalizer, moving bars, screen on the device) and devices on your network. The Android app needs no permission.

## What is tested and what is not

I'd rather tell you than let you find out.

| | State |
| --- | --- |
| Mac with Android, by cable and Wi-Fi | Works. Tested on a real tablet and phone. |
| Mac app on other Macs | Not tried yet. It isn't checked by Apple yet, so macOS warns. |
| Macs with an Intel processor | No download. You would have to build it yourself, and I haven't tried. |
| Linux | Tested on Debian 12 in a virtual machine on ARM. The Intel and AMD version has not been started yet. No download at the moment. |
| Windows | Built and partly tried in Wine. **Nobody has started it on a real Windows computer yet.** |
| iPhone and iPad | Tried with a browser of the same size, not with a real one yet. |
| Home Assistant, MQTT, GitHub, mail, Slack, OBS, printers, servers and most other services | Tried with stand-ins, not with real accounts. |
| Answering real calls, Do Not Disturb, the extra screen on a device | Built, not tried for real. |

Not possible: the equalizer and an extra screen on Windows (both need a driver), Apple Shortcuts outside the Mac, and Apple Music or Spotify lyrics from their own apps.

Not there yet: updates of the computer app by itself, your Mac's own calendars, switching between several computers, Cursor sessions, Sonos and Kodi, and the phone's microphone for the computer.

Found a problem? Open an [issue](https://github.com/cadityavardhanr2008/LapControls/issues) and say which computer and device you use. Please leave out passwords and private things.

## If something doesn't work

| Problem | What to do |
| --- | --- |
| Mac says "LapControls" Not Opened | Press Done. Then System Settings, Privacy & Security, **Open Anyway**. |
| Play Protect blocks the app | You have the first version. Get LapControls again from [Releases](https://github.com/cadityavardhanr2008/LapControls/releases/latest) and press Install under Devices. |
| The device doesn't show up on the cable | Unlock it and look for the question about USB debugging. Try another cable, because some only charge. |
| The code opens nothing | Both need the same Wi-Fi. Press "It doesn't open" for a second code. Guest networks often keep devices apart; use a cable there. |
| It's looking for my computer | Check that LapControls is open and "Connect over Wi-Fi" is on. |
| Only a clock on the screen | Your computer is locked. Unlock it. |
| A permission is on, but LapControls says it isn't | In System Settings, Privacy & Security, remove LapControls from the list and press Allow in LapControls again. |
| No lyrics | Switch on "Find lyrics online" under Music. Some songs aren't on lrclib.net, and the tile hides then. |
| Netflix doesn't move | See [Films and series](#films-and-series), step 3. |
| It's slow on an old device | Set the glass to 0 under Look, and use pages without moving bars. |
| I lost a device or sold it | Press Forget beside it under Devices. |

## Build it yourself

The panel is plain JavaScript and CSS, the computer app is Rust, and the Android app is a small Kotlin window around the panel.

| Folder | What is in it |
| --- | --- |
| `panel/` | The dashboard, shared by the website, the Android app and browsers |
| `desktop/` | The computer's app. `src/mac`, `src/linux` and `src/windows` hold what differs |
| `android/` | The Android app |
| `site/` | A website with a live demo and guides |
| `tools/` | Build scripts |
| `docs/` | Pictures, [all ready-made pages](docs/pages.md) and [how to build it](docs/building.md) |

To see the demo in your browser you only need [Node](https://nodejs.org) 20 or newer:

```bash
npm run serve
```

Then open http://127.0.0.1:8790. For the apps, see [docs/building.md](docs/building.md).

## Who made it

LapControls is by **C Aditya Vardhan Reddy**: the idea, the decisions, the design and the testing on real devices. The code, the checks and this guide were written with a lot of help from Claude, Anthropic's AI assistant.

It uses fonts and software by others. `node tools/licences.mjs` lists them with their licences, and every app carries the list. Music on the Mac goes through [mediaremote-adapter](https://github.com/ungive/mediaremote-adapter), lyrics come from [LRCLIB](https://lrclib.net), weather from [Open-Meteo](https://open-meteo.com).

[MIT License](LICENSE). Netflix, Spotify, YouTube and the other names belong to their owners. LapControls has nothing to do with them.
