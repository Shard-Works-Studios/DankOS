use dankos_update::check::{
    evaluate_check, format_check_line, format_notify_body, parse_checkupdates,
    parse_flatpak_updates, should_notify, CheckOutcome, Edition, PendingUpdates,
};
use dankos_update::config::UpdateConfig;

#[test]
fn check_logic_reports_pending_arch_updates() {
    let pending = PendingUpdates {
        arch: parse_checkupdates(
            "wolfssl 5.7.4-1 -> 5.7.6-1\nxorg-server 21.1.15-1 -> 21.1.16-1\n",
        ),
        flatpak: parse_flatpak_updates("org.kde.okular\n"),
        ..PendingUpdates::default()
    };
    let outcome = evaluate_check(true, pending.clone());
    assert!(should_notify(&outcome));
    assert_eq!(
        format_check_line(Edition::Regular, &outcome),
        "Pending updates: 3 total (Arch: 2, AUR: 0, Flatpak: 1)"
    );
    assert_eq!(
        format_notify_body(Edition::Immutable, &pending),
        "3 update(s) available (OS: 2, Flatpak: 1)"
    );
}

#[test]
fn check_logic_handles_offline_and_optional_sources() {
    let pending = PendingUpdates {
        arch: vec!["wolfssl 1 -> 2".into()],
        ..PendingUpdates::default()
    };
    assert_eq!(evaluate_check(false, pending), CheckOutcome::Offline);
    let cfg = UpdateConfig::default();
    assert!(!cfg.dankos_repo_ready());
    assert!(!cfg.image_stream_ready());
}
