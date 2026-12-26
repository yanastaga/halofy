<div align="center">

<img src="ikon.png" width="104" alt="Halofy icon">

# Halofy

**Your music, behind glass.**

A free Windows music player for Spotify Premium, with a glass interface, live lyrics and a Dynamic Island.<br>
Written entirely in Rust. No browser engine inside.

[**Download for Windows**](https://github.com/yanastaga/halofy/releases/latest) · [Set up](#set-up) · [Bahasa Indonesia](README.id.md)

![License: MIT](https://img.shields.io/badge/license-MIT-ff7a9c)
![Windows](https://img.shields.io/badge/Windows-x64-7a5cff)
![Rust](https://img.shields.io/badge/100%25-Rust-ffb35c)

<img src="docs/home.webp" alt="Halofy home screen with glass panels coloured by the current cover">

</div>

## A Dynamic Island for your desktop

Minimise Halofy or switch to another window, and your music shrinks into a small island at the top of the screen. Click it for the cover, progress and controls. Click anywhere else and it tucks itself away.

<img src="docs/island.webp" alt="The island opening from a small pill into player controls, then closing again">

## Lyrics worth looking at

Full-screen lyrics that rise line by line and fill in as they are sung, over a slow drift of colour taken from the album cover. A smaller version lives in the side panel while you browse.

<img src="docs/lyrics.webp" alt="Full-screen animated lyrics next to an album cover">

## Glass that follows the music

Every panel is lit by the song you are playing. Change the song and the whole window changes with it.

<img src="docs/now-playing.webp" alt="Home screen with the Now playing panel and lyrics preview open">

<img src="docs/playlist.webp" alt="A playlist page with cover, song list and dates">

## Small on purpose

| | |
| --- | --- |
| **App size** | About 5 MB, one file |
| **Memory** | 75 to 105 MB on our test laptop |
| **Processor** | Around 1% while playing |
| **Drawn with** | Direct2D and DirectWrite, no web view |

The Soloist player described below runs next to it and used about 85 MB more.

## What it does

- Search, browse, Liked Songs, albums, artists and podcasts
- Create and edit playlists: name, description, cover, order, add and remove
- A green check on every song that is already in one of your playlists
- Queue, devices, shuffle and Smart Shuffle, repeat, sleep timer
- Quick jump with `Ctrl+K`, media keys and the Windows media panel
- Terminal commands: `Halofy.exe play`, `pause`, `next`, `previous`, `now-playing`
- Optional: keep playing from the tray, start with Windows, light theme, reduced motion

**Not here:** offline downloads, equaliser, crossfade, friend activity, and music videos.

## Set up

You need Windows, an internet connection and **Spotify Premium**. Halofy was built and tested on Windows 11.

**1. Get the app.** Download `Halofy.exe` from [Releases](https://github.com/yanastaga/halofy/releases/latest) and put it in a folder of its own, because it keeps its settings beside itself. The file is not signed, so Windows may warn you the first time. Each release is built by GitHub from the code in this repository, with its SHA-256 next to it.

**2. Choose how music plays.**

### Option A: with the Spotify app

Have the latest Spotify desktop app installed and logged in, then open Halofy. That's all. Spotify stays quietly in the background and has to keep running.

### Option B: without the Spotify app running

Halofy can play through [Soloist](https://developer.spotify.com/personal/documentation/soloist), Spotify's own background player. It takes a few minutes, once:

1. In Halofy, click the profile button and choose **Play without the Spotify app**.
2. Create an app in [Spotify's dashboard](https://developer.spotify.com/dashboard) with the redirect address `http://127.0.0.1:8989/login`. Tick **Web API** if you are asked.
3. Paste its **Client ID** into Halofy and log in. The client secret is never needed.
4. Get your personal key from [the Soloist page](https://developer.spotify.com/dashboard/soloist) and paste it in. Halofy downloads Soloist straight from Spotify.
5. Play a song in the Spotify app, open its device list and pick **Halofy**. From then on, the Spotify app can stay closed.

In this mode you can't open Spotify's own mixes such as Discover Weekly, edit playlist folders, start a Jam or reorder the queue.

## Your data

Your login and Soloist key stay on your computer, in the `sistem` folder next to the app. Don't share that folder. Halofy has no server, no account, no ads and no tracking.

To work, it talks to Spotify, sends song titles and artists to [LRCLIB](https://lrclib.net) for lyrics, gets covers from Spotify and sometimes looks up sharper ones through Apple's and Deezer's public search, and loads its typeface from Google Fonts.

## Build it yourself

With [Rust](https://rustup.rs) and the `stable-x86_64-pc-windows-gnu` toolchain:

```
cargo run --example rakit -- Halofy.exe
```

The code comments are in Indonesian.

## Good to know

Halofy is an independent, non-commercial hobby project. **It is not made by, affiliated with, or endorsed by Spotify.** Spotify is a trademark of Spotify AB, and Dynamic Island is a trademark of Apple Inc. Soloist is not included here; it is downloaded from Spotify and covered by Spotify's terms, and so is your own use of the Spotify platform.

If you hold rights to something here and have a concern, please [open an issue](https://github.com/yanastaga/halofy/issues) and it will be dealt with.

The songs, artists, covers and lyrics in the pictures above are made up.

Halofy was called Halochord until version 4.4.1.

Released under the [MIT License](LICENSE).
