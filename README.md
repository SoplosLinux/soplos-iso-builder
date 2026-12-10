# Soplos ISO Builder 3.0

![Version](https://img.shields.io/badge/version-3.0.0--1-blue)
![License](https://img.shields.io/badge/license-GPL--3.0--or--later-green)
![Platform](https://img.shields.io/badge/platform-Linux-lightgrey)
![Tauri](https://img.shields.io/badge/Tauri-2-orange)
![Rust](https://img.shields.io/badge/Rust-1.80+-orange)
![Svelte](https://img.shields.io/badge/Svelte-4-red)

Turns a Soplos Linux installed in a virtual machine into a live ISO, step by step: it checks the system, makes the initrd of the live session, copies and cleans the system, and builds the squashfs and the ISO.

Version 3.0 replaces the shell scripts used until now to make the live ISOs of Boro, Tyron and Tyson. It is written with Tauri 2: a Rust backend and a Svelte 4 and Tailwind CSS interface. Whoever builds their own edition of Soplos with another desktop can create it from a form; its ISO is reviewed by Soplos before it becomes official.

## Screenshots

| | |
|:---:|:---:|
| ![Start](src-tauri/resources/screenshots/screenshot01.png) **Start**: what the builder needs and the way to create an edition | ![Editions](src-tauri/resources/screenshots/screenshot02.png) **Editions**, with the data and identity files of the chosen one |
| ![Details](src-tauri/resources/screenshots/screenshot03.png) **Details** of an edition | ![Prepare](src-tauri/resources/screenshots/screenshot04.png) **Prepare**: what has to be solved before building |
| ![Checks](src-tauri/resources/screenshots/screenshot05.png) **Checks** of the system | ![Build](src-tauri/resources/screenshots/screenshot06.png) **Build**: version, release date and stages |
| ![Identity](src-tauri/resources/screenshots/screenshot07.png) **Identity files** and metainfo the ISO will carry | ![History](src-tauri/resources/screenshots/screenshot08.png) **History** of the ISOs built |

## What it needs

- Soplos Linux installed in a virtual machine and worked from the live user, `liveuser`. If that user does not exist, the builder creates it.
- Free space in `/home`: at least as much as the system takes, for its copy.
- A connection to the internet, to install what is missing.

## Pages

| Page | What it does |
|------|--------------|
| Editions | Boro (GNOME), Tyron (Xfce) and Tyson (Plasma) built in, and new editions made from a form, saved in `~/.config/soplos-iso-builder/editions` |
| Prepare | Checks the system (tools of the build, GRUB for BIOS and UEFI, kernel and initrd, microcode, NVIDIA firmware, users, identity, free space) and offers to solve what is missing, after a confirmation and with the commands in view |
| Build | Sets the version and the release date and builds the ISO in four stages: prepare, copy the system, compress it and create the ISO |
| History | The ISOs already built, with their size and date, and a button that opens the folder |

The build runs as administrator and makes real changes. It does not start while a check of the system fails, it can be cancelled, and it writes what it does to `/var/log/soplos-iso-builder.log`.

## The copy of the system

- The keys of ssh and gnupg and the ISOs of earlier builds are left out.
- ISO Builder itself is removed from the copy: it is not in the ISO.
- The version and the release date chosen are written in the identity files (`os-release`, `lsb-release`, `issue`, `issue.net`) and in the AppStream metainfo of the distribution.

## Security

- The window does not run as root: only the steps that need it do, with `sudo` when it needs no password and `pkexec` otherwise.
- With `pkexec`, the password is asked once and kept for a few minutes (`org.soplos.isobuilder.run-helper` polkit policy).

## Installation

```bash
sudo apt install soplos-iso-builder
```

## Dependencies

`pkexec`, `sudo`, `rsync`, `dracut`, `squashfs-tools`, `grub-common`, `grub-pc-bin`, `grub-efi-amd64-bin`, `xorriso` and `mtools` are installed with the package. `dconf-cli` is recommended; only the GNOME edition uses it.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| F1 | About |
| Ctrl+1 to Ctrl+9 | Go to a page |
| Ctrl+Tab, Ctrl+Shift+Tab | Next or previous page |
| Ctrl+Q | Quit |

## Languages

English, Spanish, German, French, Italian, Portuguese, Romanian and Russian. It starts in the system language and falls back to English. Light and dark theme.

## Development

```bash
npm install
npm run tauri dev      # development
./package.sh           # builds the .deb, moves it to ~/Descargas/SoplosApps and removes src-tauri/target
```

The development server uses port 1435.

## License

Copyright © 2026 Sergi Perich <info@soploslinux.com>. Published under the GPL-3.0-or-later license. See `LICENSE`.
