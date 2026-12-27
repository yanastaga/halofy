<div align="center">

<img src="ikon.png" width="104" alt="Halofy icon">

# Halofy

**Your music, behind glass.**

A free music player for Spotify Premium on Windows, Mac and Linux, with a glass interface, live lyrics and a Dynamic Island.<br>
Written entirely in Rust. No browser engine inside.

[**Download**](https://github.com/yanastaga/halofy/releases/latest) · [Set up](#set-up) · [Bahasa Indonesia](README.id.md)

![License: MIT](https://img.shields.io/badge/license-MIT-ff7a9c)
![Spotify Premium required](https://img.shields.io/badge/Spotify%20Premium-required%20to%20play-1ed760)
![Windows, Mac and Linux](https://img.shields.io/badge/Windows%20%7C%20Mac%20%7C%20Linux-7a5cff)
![Rust](https://img.shields.io/badge/100%25-Rust-ffb35c)

<img src="docs/home.webp" alt="Halofy home screen with glass panels coloured by the current cover">

</div>

> [!IMPORTANT]
> **Playing music needs Spotify Premium.** With a free account you can only browse and search. Halofy plays through Spotify's own players with your own account. It doesn't unlock Premium features or download songs.

## A Dynamic Island for your desktop

Minimise Halofy or switch to another window, and your music shrinks into a small glass island at the top of the screen, tinted by the cover of the song. Click it for the title, progress and controls. Click anywhere else and it tucks itself away.

<img src="docs/island.webp" alt="The glass island on a desktop, opening from a small pill into player controls, then closing again">

## Lyrics worth looking at

Full-screen lyrics that rise line by line and fill in as they are sung, over a slow drift of colour taken from the album cover. A smaller version lives in the side panel while you browse.

<img src="docs/lyrics.webp" alt="Full-screen animated lyrics next to an album cover">

<sub>The lyrics in this recording are sample text.</sub>

## Glass that follows the music

Every panel is lit by the song you are playing. Change the song and the whole window changes with it.

<img src="docs/now-playing.webp" alt="Home screen with the queue open in the side panel">

<img src="docs/playlist.webp" alt="A playlist page with cover, song list and dates">

## Light on purpose

| | |
| --- | --- |
| **App size** | One file of about 9 MB on Windows |
| **Memory** | 175 to 215 MB |
| **Processor** | About 10% of one core while playing |
| **Kept on disk** | Settings, your login and song lists. No lyrics or covers. Soloist keeps its own song cache, up to 100 MB |
| **Drawn with** | OpenGL, no web view |

Measured on our Windows laptop. The Soloist player described below runs next to it and used about 85 MB more.

Lyrics and covers for the next songs are fetched ahead and kept in memory, so they are usually there the moment you skip.

## What it does

- Search, browse, Liked Songs, albums, artists and podcasts
- Create and edit playlists: name, description, cover, order, add and remove
- A green check on every song that is already in one of your playlists
- Queue, devices, shuffle and Smart Shuffle, repeat, sleep timer
- Quick jump with `Ctrl+K`, media keys and your system's media controls
- Terminal commands such as `play`, `pause`, `next`, `previous` and `now-playing`
- Optional: keep playing from the tray, start with the computer, normalize volume, light theme, reduced motion

**Not here:** offline downloads, equaliser, crossfade, friend activity, and music videos.

## Set up

You need an internet connection and **Spotify Premium** to play music.

### 1. Get the app

Download the file for your computer from [Releases](https://github.com/yanastaga/halofy/releases/latest).

| Computer | File |
| --- | --- |
| **Windows** 64-bit | `Halofy.exe` |
| **Mac** with Apple silicon (M1 or newer) | `Halofy-mac.zip` |
| **Linux** on Intel or AMD | `Halofy-linux-x64.tar.gz` |
| **Linux** on ARM | `Halofy-linux-arm64.tar.gz` |

**Windows:** put `Halofy.exe` in a folder of its own, for example `Halofy` in your Documents, and open it. It keeps its settings beside itself. The file is not signed, so Windows may show a blue warning the first time. If you downloaded it from this page, choose **More info**, then **Run anyway**.

**Mac:** unzip the file, move Halofy to **Applications** and open it. It isn't signed with an Apple developer account, so macOS will stop it the first time. If you downloaded it from this page, open **System Settings > Privacy & Security**, scroll down and choose **Open Anyway**.

**Linux:** you need a 2024 or newer system, such as Ubuntu 24.04. Unpack the file and run `halofy` from the folder. To add it to your app menu, run `./halofy --pasang` once. The Dynamic Island needs X11 or XWayland, which most desktops have.

Each release is built by GitHub from the code in this repository, with the SHA-256 of every file in `SHA256SUMS.txt`.

> [!NOTE]
> Halofy is made and used every day on Windows 11. The Mac and Linux versions are new: each change is tested on GitHub's computers with sample data, but they have had little use on real desktops so far. If something is off, please [open an issue](https://github.com/yanastaga/halofy/issues).

### 2. Choose how music plays

Halofy only plays through Spotify's own players, so playing always needs Premium.

| | A. With the Spotify app | B. With Soloist |
| --- | --- | --- |
| **Works on** | Windows | Windows, Mac and Linux |
| **Setup** | None | A few minutes, once |
| **Spotify app** | Has to stay open in the background | Can stay closed after setup |
| **Best for** | Trying Halofy out | Using Halofy every day |

**For A,** install the latest Spotify desktop app, log in there, then open Halofy. That's all.

**For B,** follow the three steps below. [Soloist](https://developer.spotify.com/personal/documentation/soloist) is Spotify's own background player, and Halofy downloads it straight from Spotify. You need the Spotify desktop app once, in the last step.

**With Spotify Free,** do step 1 below and choose **Just browse** in step 2. Spotify wants the owner of the Client ID to have Premium, so ask a friend or family member with Premium to [add you to theirs](#setting-it-up-for-family-or-friends).

### 3. Set up Soloist

On Windows, click the profile button at the top right and choose **Play without the Spotify app**. On Mac and Linux, the same window is called **Connect to Spotify**. It walks you through these steps.

**Step 1: connect your account**

<img src="docs/setup-1.webp" width="560" alt="First setup window, with buttons to open the dashboard and copy the address, and a field for the Client ID">

1. Click **Open dashboard**, log in with your Spotify account and choose **Create app**.
2. Give it any name and description.
3. Click **Copy address** in Halofy and paste it under **Redirect URIs**, then click **Add**. It has to be exactly `http://127.0.0.1:8989/login`.
4. Tick **Web API** if you are asked, accept Spotify's terms and save.
5. Copy the **Client ID** from the app's page, paste it into Halofy and click **Log in**. Your browser opens; choose **Agree**. Halofy never needs the client secret.

**Step 2: add the player**

<img src="docs/setup-2.webp" width="560" alt="Second setup window, with a field for the Soloist key and a Just browse button">

1. Click **Open page** and create your Soloist key there.
2. Paste it into Halofy and click **Install player**. The download is about 10 MB.

The key is personal, like a password. Don't share it.

**Step 3: pick Halofy once**

<img src="docs/setup-3.webp" width="560" alt="Third setup window, waiting for Halofy to be picked in Spotify">

1. Open the Spotify app on the same computer, with the same account, and play any song.
2. Click the devices icon at the bottom right and choose **Halofy**.
3. If your computer asks about network access, choose **Allow**.

Halofy says you're all set. From now on the Spotify app can stay closed.

### If something goes wrong

| What you see | What to do |
| --- | --- |
| The browser says the redirect address is invalid | Open your app in the dashboard, click **Edit** next to **App details**, and check that the address is exactly `http://127.0.0.1:8989/login`, with `http` and no slash at the end. |
| "A Client ID has 32 letters and numbers" | Copy the Client ID again. The client secret looks similar but won't work. |
| Halofy is not in Spotify's device list | Keep the setup window open, check that both use the same account, and allow Halofy and Soloist through your firewall. |
| Login works, but your library stays empty | If the Client ID belongs to someone else, they have to add you first. See below. |
| "The player keeps stopping" | Create a new Soloist key. In Halofy, choose **Log out** in the profile menu, then do the setup again with the new key. |
| Music stops a few minutes after the screen turns off, on battery | The computer goes to sleep. On Windows, open **Settings > System > Power & battery** and set a longer sleep time on battery. |

Spotify makes each Soloist version stop working after 90 days. Halofy fetches a new one by itself before that.

### Setting it up for family or friends

They don't each need an app in the dashboard. Open yours, go to **User Management** and add their name and the exact email of their Spotify account. Spotify allows [up to five people besides you](https://developer.spotify.com/personal/documentation/web-api/concepts/user-management). They can then use your Client ID in step 1. To play music, each of them needs Spotify Premium and their own Soloist key.

### What Soloist can't do

With Soloist you can't open Spotify's own mixes such as Discover Weekly, edit playlist folders, start a Jam or reorder the queue. To switch back on Windows, open the profile menu and choose **Use the Spotify app instead**.

## Your data

Your login and Soloist key stay on your computer, in a folder called `sistem`. Don't share that folder. You'll find it next to `Halofy.exe` on Windows, in `~/Library/Application Support/Halofy` on Mac and in `~/.local/share/halofy` on Linux. Halofy has no server, no account, no ads and no tracking.

To work, it talks to Spotify, sends song titles and artists to [LRCLIB](https://lrclib.net) for lyrics, gets covers from Spotify and sometimes looks up sharper ones through Apple's and Deezer's public search, and loads its typeface from Google Fonts.

## Built in Rust

All of Halofy's own code is Rust, about 19,000 lines. There is no Electron and no web view: the window, the lyrics and the island are drawn with OpenGL through [`femtovg`](https://crates.io/crates/femtovg), in windows from [`winit`](https://crates.io/crates/winit). All three systems share the same interface code.

The sound is the one part that isn't ours. It comes from the Spotify app or from Soloist, which are Spotify's own closed-source programs and are not in this repository.

### Build it yourself

Install [Rust](https://rustup.rs) and get the code:

```
git clone https://github.com/yanastaga/halofy
cd halofy
```

On Mac or Linux:

```
cargo run --locked --example rakit -- "$PWD/Halofy.zip"
```

Use a name ending in `.tar.gz` on Linux. On 64-bit Windows:

```
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu run --locked --example rakit -- Halofy.exe
```

This packs Halofy with its icon and version details. Use it instead of `cargo build`, which leaves those out. To run the tests, use `cargo test --locked`, with the same `+stable-x86_64-pc-windows-gnu` on Windows.

### Find your way around

File names and comments are in Indonesian.

| File | What it does |
| --- | --- |
| `app.rs` | App state, pages and playback |
| `jendela.rs` | The window and its events |
| `tampilan.rs`, `kanvas.rs`, `mesin.rs` | Drawing the interface |
| `pulau.rs` | Dynamic Island |
| `lirik.rs`, `lirikan.rs` | Finding lyrics and animating them |
| `soloist.rs`, `siap.rs` | Soloist and its setup |
| `masuk.rs`, `web.rs` | Login and Spotify's Web API |
| `cari.rs`, `windows/spotify.rs` | Working with the Spotify app |
| `windows/`, `unix/` | The parts that differ between systems |
| `examples/rakit.rs` | Packing the app for each system |

## Good to know

Halofy is an independent, non-commercial hobby project. **It is not made by, affiliated with, or endorsed by Spotify.** Spotify is a trademark of Spotify AB, and Dynamic Island is a trademark of Apple Inc. Soloist is not included here; it is downloaded from Spotify and covered by Spotify's terms, and so is your own use of the Spotify platform.

If you hold rights to something here and have a concern, please [open an issue](https://github.com/yanastaga/halofy/issues) and it will be dealt with.

The pictures above show Halofy in use. Song names, artist names and covers in them belong to their owners, and the lyrics in the recording are sample text.

Halofy was called Halochord until version 4.4.1.

Released under the [MIT License](LICENSE).
