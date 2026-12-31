# DankOS system updater

DankOS is kept and updated in place. Existing installs receive every updater
fix through the update path. A reinstall is not required.

The updater applies a full-system update from one action: pacman and Flatpak on
Regular, and a new Btrfs deployment on Immutable. Every OS update takes a
snapshot or stages a deployment first. Rollback is one command.

## One-click update

- KDE notification **Update now**
- Application launcher **DankOS Updater** with the `dankos-logo` icon
- Native updater window with the DankOS dark theme, custom chrome, plain-words
  progress steps, an expandable details log, and visible error codes

The oneshot check timer only looks for updates and notifies. It never applies
an update on its own, and nothing from the updater stays resident after login.

One polkit action, `org.dankos.update`, covers update, rollback, and migration.
The native window asks for that action once.

## One-command rollback

```bash
dankos-update --rollback
dankos-immutable-update --rollback
```

Regular writes the restored Snapper snapshot subvolume into `limine.conf`,
because Limine pins `rootflags=subvol=/@` and a default-subvolume change would
otherwise have no effect. Immutable writes `/arkdep/active` and renders Limine
from that pointer. A boot counter falls back to the previous deployment or
snapshot after a failed boot.

## In-place migration from 29.1

```bash
dankos-update --migrate
dankos-update --rollback-migration
```

The 29.1 Immutable laptop layout boots Btrfs `/@` with `rootflags=subvol=/@ rw`
through Limine, keeps `/arkdep/deployments/dankos-initial/rootfs`, and may be
missing the Arkdep CLI and the pacman keyring. `dankos-copilotd` and
`dankos-voice` live under `/usr/local`. `/home` is the separate `/@home`
subvolume.

`--migrate` snapshots the current root first, initializes the missing keyring,
adds the signed `[dankos]` repo with `SigLevel = Required`, installs the
updater, switches Immutable onto the active-deployment layout, removes old tray
autostart pieces, and leaves `/home` and `/usr/local` untouched. Regular 29.1
gets the same updater, repo, keyring, and snapshot path, and keeps booting `/@`
until a later rollback writes a snapshot subvolume into Limine.

`--rollback-migration` restores the pre-migration snapshot and pins Limine back
to `/@`.

## Signed sources

`/etc/dankos/update.conf` enables the DankOS pacman repo and the Immutable
image stream by default. The repo requires signatures. The image stream
manifest is verified with minisign, and each split stays under 2 GB.

No production signing key is created in this tree. CI uses a throwaway test
key. The real key is created only after Matt says yes:

```bash
minisign -G -p dankos-update.pub -s dankos-update.key
gpg --full-generate-key
gpg --export --armor > dankos-repo.gpg
```

Keep the secret keys offline. Install the public minisign key at
`/usr/share/dankos/dankos-update.pub` and the pacman key through `pacman-key`.

## Credits

The one-click atomic update and one-command rollback experience follows ideas
from [AgenticLinux](https://github.com/ericcurtin/agenticlinux) and
[AgentUX](https://github.com/agentux-os).

In-place migration reuses proven approaches from:

- [Bazzite](https://docs.bazzite.gg/Installing_and_Managing_Software/Updates_Rollbacks_and_Rebasing/rebase_guide/) and Universal Blue: pin the current deployment, switch the boot target, reboot, and keep user data
- [bootc / rpm-ostree rebase](https://bootc.dev/bootc/man/bootc-install-to-existing-root.8.html): stage the new root beside the running system and carry `/var` and home across
- SteamOS: write the inactive slot, keep the previous slot for rollback, and leave user data in place
- [Arkdep migrations](https://docs.arkanelinux.org/arkdep/migrations/): run a migration on the existing install, then switch the default deployment

DankOS keeps its own Btrfs, Snapper, and Limine stack.
