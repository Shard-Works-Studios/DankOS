use dankos_update::boot::{arm, check_and_fallback, mark_complete};
use std::env;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn boot_guard_falls_back_on_second_unconfirmed_boot() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp = env::temp_dir().join(format!("dankos-boot-guard-{nanos}"));
    fs::create_dir_all(&tmp).unwrap();
    env::set_var("DANKOS_UPDATE_PREFIX", &tmp);

    arm("dep-new", "dep-old").unwrap();
    assert_eq!(check_and_fallback().unwrap(), None);
    assert_eq!(check_and_fallback().unwrap(), Some("dep-old".to_string()));
    assert_eq!(check_and_fallback().unwrap(), None);

    arm("dep-new", "dep-old").unwrap();
    assert_eq!(check_and_fallback().unwrap(), None);
    mark_complete().unwrap();
    assert_eq!(check_and_fallback().unwrap(), None);

    env::remove_var("DANKOS_UPDATE_PREFIX");
    let _ = fs::remove_dir_all(&tmp);
}
