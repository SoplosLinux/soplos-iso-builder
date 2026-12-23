# Changelog

All notable changes to Soplos ISO Builder are documented in this file.

## [3.0.0-7] - 2026-12-23

### Fixed

- The ISOs made in "My ISOs" carried the monitors of the machine they were made on, in the home of
  the live user and in the login screen of Plasma. They are left out of the copy, in the four
  editions, so the live session takes the real monitor of each computer:
  - `monitors.xml` of GNOME, and `kwinoutputconfig.json` and `kscreen` of Plasma, are new rules in
    the list of files that are not copied.
  - The names of monitors inside the settings of Dolphin and of the Xfce desktop are taken out of
    the copy; the rest of those files stays.
  - The machine the ISO is made on is not touched.
- Settings saved before get the new rules once; what the user changes afterwards is kept.

## [3.0.0-6] - 2026-12-23

### Fixed

- Settings of the live user that did not reach a new user of the installed system, found by
  comparing the home of the live session with `/etc/skel` in the four ISOs:
  - Boro saved only dconf. It now has a list of files too: the programs that open each kind of
    file (a `.deb` opened with File Roller and not with Soplos Store), GTK, the shells and the
    default terminal. The list can be seen and changed in "My ISOs".
  - Tyron and Tyson did not save dconf, so programs of GTK asked for an icon theme that is no
    longer installed. It is saved as in Boro and Sway when `dconf-cli` is installed.
  - All of them: the settings of Soplos Terminal, btop and htop. Tyson: the fonts, Ark and the
    trash. Sway: the folder of the screenshots.
  - Tyron and Sway: the launcher of the default terminal (`custom-TerminalEmulator`), which was
    named in the settings and was not there for the new user.
- The search history of Mousepad, its open files and the keyboard of ibus are taken out of the
  dconf that is saved.
- The links to the themes in `/etc/skel` point to Soplos-Dark and Soplos-Light, in the four
  editions. Boro shows its list of links in "My ISOs" too.
- Settings saved before get all of this once; what the user changes afterwards is kept.

### Removed

- What was left of fish, Ghostty and Kitty, replaced by Soplos Terminal, in the homes, in
  `/etc/skel` and in the lists of files.
- The links to the Orchis themes, replaced by the Soplos ones, in the homes and in `/etc/skel`.

## [3.0.0-5] - 2026-12-23

### Fixed

- The ISOs of the four official editions carried traces of the live user: the Firefox profile
  (history, cookies and open tabs), which is now in `~/.config/mozilla` and not in `~/.mozilla`,
  the recent files, drafts and session of the GNOME text editor, and histories of other programs,
  also of root. They are left out of the copy.
- Rules added by a new version now reach the settings saved in "My ISOs". They are added once, at
  the end of the list of what is left out; a rule taken out afterwards stays out.

## [3.0.0-4] - 2026-12-20

### Fixed

- The Sway edition saves the settings kept in dconf (icon theme, GTK theme, cursor and font) for
  new users the way the Boro edition does: they are dumped from the user, what belongs to the
  machine is taken out and they are compiled to `/etc/skel`. It is part of saving the desktop
  settings, so it also works with settings saved before. It replaces the change of 3.0.0-3,
  which copied the file of dconf as it was and did not reach a list already saved.

## [3.0.0-3] - 2026-12-20

### Fixed

- The Sway edition did not take the settings kept in dconf (icon theme, GTK theme, cursor and
  font) from the home of the user to `/etc/skel`, so a new user of the installed system did not
  get them. `.config/dconf/user` is now one of the files of the Sway edition.

## [3.0.0-2] - 2026-12-17

### Added

- Official `sway` edition (`Soplos Linux Sway`) in "My ISOs", with `greetd` display manager,
  Sway/Waybar/Fuzzel/Mako/SwayOSD/Thunar skel sync rules, Orchis-Orange theme links, and
  built-in identity/inspect/build support.

## [3.0.0-1] - 2026-12-10

### Added

- AppStream metainfo (`org.soplos.isobuilder.metainfo.xml`), installed in
  `/usr/share/metainfo`, with the description of the program and the notes of every version
  in eight languages. Software centers and the releases panel of soplos.org read it from
  the package.
- Screenshots of the program, shown in the metainfo and installed with the package.
- `README.md`, with badges, screenshots and the description of the program.

## [3.0.0] - 2026-12-09

First stable release: the program is no longer in alpha.

### Fixed

- In virtual machines, with WebKitGTK 2.54 the window showed only the parts that changed,
  in pieces and flickering. Turning off the DMA-BUF renderer of WebKitGTK, which kept the
  window from staying blank on virtual GPUs, is what triggers this in 2.54. In a virtual
  machine the renderer now stays on and uses shared memory instead of the graphics card
  (`WEBKIT_DMABUF_RENDERER_FORCE_SHM`). On real hardware nothing is set and WebKitGTK uses
  its own renderer. Either variable set by the user is respected.

## [3.0.0-3-alpha] - 2026-12-06

### Added

- A polkit policy (`org.soplos.isobuilder.run-helper`, `auth_admin_keep`): when the build
  needs `pkexec`, the password is asked once and kept for a few minutes, as in the other
  Soplos apps. The package depends on `pkexec`.

### Fixed

- The language of the interface follows the one of the session (`LANGUAGE`, `LC_ALL`,
  `LC_MESSAGES`, `LANG`, as gettext reads them) instead of the one WebKit reports, which
  did not always match it.
- The version of the ISO goes by itself in its identity: `VERSION_ID` of os-release,
  `DISTRIB_RELEASE` of lsb-release and the release of the metainfo (with the release
  date, the day of the build when it is left empty). The rest of those files stays as the
  machine has it, and a file the user edits goes as it was written.
- `dconf-cli` is no longer a dependency of the package, only a recommendation: only Boro
  (GNOME) uses it, and Tyron and Tyson do not have to install it.

### Changed

- The official ISOs (Boro, Tyron and Tyson) have a section of their own, "My ISOs", apart
  from the community editions. It is for the developer of Soplos: it stays out of the
  sidebar until Ctrl+Shift+D shows it, as the batch page of Kernel Installer.
  They are built from the machine as it is, as the scripts
  `gsettings`, `initrd` and `iso` did: nothing is generated, replaced or fixed. `/home/iso`
  is never modified (only the squashfs is put in it while the ISO is made), the identity
  files go as the machine has them unless the user writes their own text, and no check of
  the system stops the build.
- Everything the build does is on one page and can be changed: version, file name, folder,
  owner, volume name, hostname, live user, compression, each step (initrd, GNOME settings
  to `/etc/skel`, desktop settings of Tyron and Tyson to `/etc/skel` with their files and
  links, dconf to the live user, the check of gdm3, removing ISO Builder from the ISO), the
  rules of rsync, what is removed from the copy and the identity files. The settings are
  saved per edition in `~/.config/soplos-iso-builder/official/` and can be taken back to
  the ones of the scripts.

## [3.0.0-2-alpha] - 2026-12-05

### Changed

- Updated the built-in GRUB2 live theme (`boot/grub/themes/soploslinux`) and its
  templates (`grub.cfg.tpl`, `theme.txt.tpl`) to the new Soplos v2 visual style
  with `Noto Sans` / `DejaVu Sans Mono` fonts.

### Fixed

- `tree()` in `helper/steps.rs` now preserves existing files under
  `boot/grub/themes/` in `/home/iso` (including custom `theme.txt` and assets)
  instead of overwriting them with the embedded defaults on every build.

## [3.0.0-1-alpha] - 2026-12-05

First version of the new Soplos ISO Builder, written in Tauri 2, Rust and Svelte. It
replaces the shell scripts used until now to make the live ISOs of Boro, Tyron and
Tyson from their virtual machines. This alpha checks and prepares the system and
builds the ISO: the tree of the ISO, the settings of the desktop (GNOME), the initrd,
a copy of the system, its cleaning, the squashfs and the ISO.

### Added

- A cover page that says what the builder does and what it needs (a Soplos
  installed in a virtual machine and worked from the live user, free space in
  `/home` and a connection to the internet), with the way into the manager of the
  ISOs of Soplos and a line with the state of the system.
- A manager with sections in a sidebar: Editions, Prepare, Build and History.
- Editions: Boro, Tyron and Tyson are built in, and a new edition can be made from
  a form and is saved in `~/.config/soplos-iso-builder/editions`. Its session
  manager is chosen among the ones installed in the system (the units with
  `Alias=display-manager.service`), with the one in use as the default, and a note
  when Soplos Linux Installer does not know it.
- Identity files of an edition (`os-release`, `lsb-release`, `issue`, `issue.net`)
  written as the package `soplos-release` writes them; for an edition of the
  community they go into the copy of the system.
- Prepare: the system is checked (tools of the build, GRUB for BIOS and UEFI, the
  kernel in use and its initrd, microcode, firmware of NVIDIA, the live user and
  any other user, the identity of the system, free space) and what is missing is
  shown as a solution that the builder runs as administrator after a
  confirmation, with `sudo` when it needs no password and `pkexec` otherwise:
  - The live user is created as in the virtual machines of Soplos: no password,
    the groups of its edition that exist in the system, and passwordless `sudo`,
    with the rule checked by `visudo` before it is put in place.
  - The other users are offered for removal only once the live user exists, and
    only from its session, with a confirmation that names each of them.
  - The missing tools, the advised packages and the microcode are installed with
    `apt-get`.
  - The commands of each solution can be seen and copied.
- Build: the version of the ISO can be changed and the build is started after a
  confirmation. It runs as administrator (`sudo -n` when it needs no password,
  `pkexec` otherwise), does not start while a check of the system fails, shows what it
  does in the bar of jobs, in four stages, and can be cancelled. The build runs the
  commands for real and writes them to `/var/log/soplos-iso-builder.log`. The copy
  of the system leaves out the keys of ssh and gnupg and the ISOs of earlier builds.
  The settings of Xfce (Tyron) and Plasma (Tyson) are saved to `/etc/skel` from the home of
  the user, file by file from an allowed list, with the links of the themes and without what
  belongs to the machine.
  ISO Builder itself is installed in the machine the ISO is made from, and it is
  removed from the copy (the package, its files and its settings): it is not in the ISO.
  The version and the release date chosen when building are written in the copy, in
  the identity files and in the AppStream metainfo of the distribution (its list of
  releases is replaced by the one of the build). The files of the tree of the ISO
  (`/home/iso`) are written over the ones of an earlier build.
- History: the ISOs already in the folder of the live user, with their size and
  date, and a button that opens the folder.
- The tree of the ISO (`/home/iso`): its static files are carried by the program
  and the files that depend on the edition are generated from templates.
- The initrd of the live session is generic and large on purpose (about 300 MB),
  so that the live session starts on any hardware.
- Interface in eight languages: English, Spanish, German, French, Italian,
  Portuguese, Romanian and Russian.
- Light and dark theme, and a window without the frame of the system.
