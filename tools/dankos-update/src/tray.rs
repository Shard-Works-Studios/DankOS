use crate::notify::launch_rollback_terminal;
use crate::notify::launch_update_terminal;
use crate::state::UpdateState;
use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use std::process::{Command, Stdio};
use std::thread;

struct UpdaterTray {
    immutable: bool,
}

impl ksni::Tray for UpdaterTray {
    fn id(&self) -> String {
        "dankos-update".into()
    }

    fn icon_name(&self) -> String {
        "dankos-logo".into()
    }

    fn title(&self) -> String {
        "DankOS Updater".into()
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let immutable = self.immutable;
        let reboot_required = UpdateState::load().reboot_required;
        let mut items = vec![
            StandardItem {
                label: "Update now".into(),
                icon_name: "dankos-logo".into(),
                activate: Box::new(move |_| launch_update_terminal(immutable)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Roll back last update".into(),
                icon_name: "edit-undo".into(),
                activate: Box::new(move |_| launch_rollback_terminal(immutable)),
                ..Default::default()
            }
            .into(),
        ];
        if reboot_required {
            items.push(
                StandardItem {
                    label: "Reboot now".into(),
                    icon_name: "system-reboot".into(),
                    activate: Box::new(|_| request_reboot()),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

pub fn run_tray(immutable: bool) -> i32 {
    let tray = UpdaterTray { immutable };
    match tray.spawn() {
        Ok(_handle) => {
            thread::park();
            0
        }
        Err(err) => {
            eprintln!("error: tray unavailable: {err}");
            1
        }
    }
}

pub fn request_reboot() {
    let _ = Command::new("systemctl")
        .args(["reboot"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
