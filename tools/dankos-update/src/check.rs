#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PendingUpdates {
    pub arch: Vec<String>,
    pub aur: Vec<String>,
    pub flatpak: Vec<String>,
    pub image: bool,
}

impl PendingUpdates {
    pub fn arch_count(&self) -> usize {
        self.arch.len()
    }

    pub fn aur_count(&self) -> usize {
        self.aur.len()
    }

    pub fn flatpak_count(&self) -> usize {
        self.flatpak.len()
    }

    pub fn image_count(&self) -> usize {
        usize::from(self.image)
    }

    pub fn total(&self) -> usize {
        self.arch_count() + self.aur_count() + self.flatpak_count() + self.image_count()
    }

    pub fn has_os_updates(&self) -> bool {
        self.arch_count() + self.aur_count() + self.image_count() > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Regular,
    Immutable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    Offline,
    UpToDate,
    Pending(PendingUpdates),
}

pub fn parse_checkupdates(stdout: &str) -> Vec<String> {
    parse_named_lines(stdout)
}

pub fn parse_aur_updates(stdout: &str) -> Vec<String> {
    parse_named_lines(stdout)
}

pub fn parse_flatpak_updates(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != "Application" && *line != "Application ID")
        .map(ToOwned::to_owned)
        .collect()
}

pub fn arkdep_diff_has_updates(stdout: &str) -> bool {
    let text = stdout.trim();
    if text.is_empty() {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    !(lower.contains("up to date")
        || lower.contains("no updates")
        || lower.contains("identical")
        || lower.contains("already on"))
}

pub fn checkupdates_has_updates(exit_code: i32, stdout: &str) -> bool {
    exit_code == 0 && !parse_checkupdates(stdout).is_empty()
}

pub fn evaluate_check(online: bool, pending: PendingUpdates) -> CheckOutcome {
    if !online {
        return CheckOutcome::Offline;
    }
    if pending.total() == 0 {
        CheckOutcome::UpToDate
    } else {
        CheckOutcome::Pending(pending)
    }
}

pub fn should_notify(outcome: &CheckOutcome) -> bool {
    matches!(outcome, CheckOutcome::Pending(_))
}

pub fn format_check_line(edition: Edition, outcome: &CheckOutcome) -> String {
    match outcome {
        CheckOutcome::Offline => "No network; skipped update check.".to_string(),
        CheckOutcome::UpToDate => match edition {
            Edition::Regular => "DankOS is up to date (0 pending updates).".to_string(),
            Edition::Immutable => "DankOS Immutable is up to date (0 pending updates).".to_string(),
        },
        CheckOutcome::Pending(pending) => match edition {
            Edition::Regular => format!(
                "Pending updates: {} total (Arch: {}, AUR: {}, Flatpak: {})",
                pending.total(),
                pending.arch_count(),
                pending.aur_count(),
                pending.flatpak_count()
            ),
            Edition::Immutable => format!(
                "Pending updates: {} total (OS: {}, Flatpak: {})",
                pending.total(),
                pending.arch_count() + pending.image_count(),
                pending.flatpak_count()
            ),
        },
    }
}

pub fn format_notify_body(edition: Edition, pending: &PendingUpdates) -> String {
    match edition {
        Edition::Regular => format!(
            "{} update(s) available (Arch: {}, AUR: {}, Flatpak: {})",
            pending.total(),
            pending.arch_count(),
            pending.aur_count(),
            pending.flatpak_count()
        ),
        Edition::Immutable => format!(
            "{} update(s) available (OS: {}, Flatpak: {})",
            pending.total(),
            pending.arch_count() + pending.image_count(),
            pending.flatpak_count()
        ),
    }
}

fn parse_named_lines(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_checkupdates_reads_package_lines() {
        let out = "wolfssl 5.7.4-1 -> 5.7.6-1\nxorg-server 21.1.15-1 -> 21.1.16-1\n";
        let pkgs = parse_checkupdates(out);
        assert_eq!(pkgs.len(), 2);
        assert!(pkgs[0].starts_with("wolfssl"));
        assert!(pkgs[1].starts_with("xorg-server"));
    }

    #[test]
    fn parse_flatpak_skips_header_and_blanks() {
        let out = "Application\n\norg.mozilla.firefox\ncom.spotify.Client\n";
        assert_eq!(
            parse_flatpak_updates(out),
            vec![
                "org.mozilla.firefox".to_string(),
                "com.spotify.Client".to_string()
            ]
        );
    }

    #[test]
    fn offline_check_never_notifies() {
        let pending = PendingUpdates {
            arch: vec!["wolfssl 1 -> 2".into()],
            ..PendingUpdates::default()
        };
        let outcome = evaluate_check(false, pending);
        assert_eq!(outcome, CheckOutcome::Offline);
        assert!(!should_notify(&outcome));
        assert_eq!(
            format_check_line(Edition::Regular, &outcome),
            "No network; skipped update check."
        );
    }

    #[test]
    fn pending_updates_notify_and_count() {
        let pending = PendingUpdates {
            arch: vec!["wolfssl 1 -> 2".into(), "xorg-server 1 -> 2".into()],
            aur: vec!["brave-bin 1 -> 2".into()],
            flatpak: vec!["com.spotify.Client".into()],
            image: false,
        };
        let outcome = evaluate_check(true, pending.clone());
        assert!(should_notify(&outcome));
        assert_eq!(pending.total(), 4);
        assert_eq!(
            format_check_line(Edition::Regular, &outcome),
            "Pending updates: 4 total (Arch: 2, AUR: 1, Flatpak: 1)"
        );
        assert_eq!(
            format_notify_body(Edition::Regular, &pending),
            "4 update(s) available (Arch: 2, AUR: 1, Flatpak: 1)"
        );
    }

    #[test]
    fn immutable_counts_os_and_flatpak() {
        let pending = PendingUpdates {
            arch: vec!["linux 1 -> 2".into()],
            flatpak: vec!["org.kde.okular".into()],
            image: false,
            ..PendingUpdates::default()
        };
        let outcome = evaluate_check(true, pending);
        assert_eq!(
            format_check_line(Edition::Immutable, &outcome),
            "Pending updates: 2 total (OS: 1, Flatpak: 1)"
        );
    }

    #[test]
    fn empty_check_is_up_to_date() {
        let outcome = evaluate_check(true, PendingUpdates::default());
        assert_eq!(outcome, CheckOutcome::UpToDate);
        assert!(!should_notify(&outcome));
    }

    #[test]
    fn checkupdates_exit_codes() {
        assert!(checkupdates_has_updates(0, "wolfssl 1 -> 2\n"));
        assert!(!checkupdates_has_updates(2, ""));
        assert!(!checkupdates_has_updates(1, "error\n"));
    }

    #[test]
    fn arkdep_diff_detects_image_updates() {
        assert!(!arkdep_diff_has_updates(""));
        assert!(!arkdep_diff_has_updates("System is up to date"));
        assert!(arkdep_diff_has_updates("linux 6.12.1 -> 6.12.2"));
    }
}
