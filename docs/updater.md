# DankOS system updater

DankOS updates the full system from one action: pacman and Flatpak on Regular,
and a new Btrfs deployment on Immutable. Every OS update takes a snapshot or
stages a deployment first. Rollback is one command.

## One-click update

- KDE notification **Update now**
- Application launcher **DankOS Updater** with the `dankos-logo` icon
- Tray item **DankOS Updater** with **Update now**

The timer only checks and notifies. It never applies an update on its own.

## One-command rollback

```bash
dankos-update --rollback
dankos-immutable-update --rollback
```

The same **Roll back last update** action is on the tray, the launcher, and the
result notification. Regular restores the Snapper pre-update snapshot and syncs
Limine. Immutable promotes the previous deployment and syncs Limine. If a reboot
is required, the updater says so and offers **Reboot now**.

## Feedback

Success and failure both print a clear result and send a KDE notification.
Offline checks skip without applying anything.

## Credits

The one-click atomic update and one-command rollback experience follows ideas
from [AgenticLinux](https://github.com/ericcurtin/agenticlinux) and
[AgentUX](https://github.com/agentux-os). DankOS keeps its own Btrfs, Snapper,
and Limine stack rather than switching to bootc.
