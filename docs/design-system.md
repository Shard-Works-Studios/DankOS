# DankOS design system

Shared visual language for Welcome, the package installer, the updater window, and Dank Builder.

Tokens live in `shared/design/tokens.json`. The `dankos-design` crate generates Rust constants at build time and writes the Qt stylesheet, QML singleton, and CSS variables into `shared/design/generated/`.

## Credits

- Layout reference: [CachyOS Package Installer](https://github.com/CachyOS/packageinstaller) v2.1.0 by CachyOS and contributors (GPL-3.0). DankOS reuses the sidebar, search, hero, and card structure with original DankOS branding. No CachyOS logos or source files are copied.
- Welcome reference: [CachyOS Hello](https://github.com/CachyOS/cachyos-welcome) by CachyOS and contributors.
- Interface icons: [Lucide](https://lucide.dev/) by Lucide contributors (ISC).
- Fonts: [Inter](https://github.com/rsms/inter) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono), both SIL Open Font License 1.1.
- AppStream metadata: freedesktop AppStream catalogs shipped by `archlinux-appstream-data`.

## Delivery

`dankos-design`, `dankos-welcome`, and `dankos-package-installer` ship in the Regular and Immutable ISOs through the local `[dankos]` repository. Existing installs receive the same packages through `dankos-update`.
