use crate::defaults::{Bind, Defaults};
use crate::kconfig::{
    active_of, join_keys, keys_equal, normalize_key, normalize_keys, split_keys, Ini, ShortcutLine,
};
use crate::stamp::Stamp;

#[derive(Debug, Clone, Default)]
pub struct MergeReport {
    pub applied: Vec<String>,
    pub preserved: Vec<String>,
    pub stolen: Vec<String>,
    pub conflicts: Vec<String>,
}

pub fn merge_shortcuts(
    user: &mut Ini,
    defaults: &Defaults,
    stamp: &Stamp,
    tiling: bool,
) -> MergeReport {
    let mut report = MergeReport::default();
    steal_kde_defaults(user, defaults, stamp, &mut report);

    let wanted = defaults.binds_for_layer(tiling);
    for bind in &wanted {
        apply_bind(user, bind, stamp, &wanted, &mut report);
    }

    if tiling {
        disable_float_layer(user, defaults, stamp, &mut report);
    } else {
        disable_tile_layer(user, defaults, stamp, &mut report);
    }

    report
}

fn steal_kde_defaults(
    user: &mut Ini,
    defaults: &Defaults,
    stamp: &Stamp,
    report: &mut MergeReport,
) {
    for steal in &defaults.steal {
        let current = user.get(&steal.group, &steal.action).map(str::to_string);
        let active = active_of(current.as_deref());
        if active.is_empty() {
            continue;
        }
        let owned = stamp.owned(&steal.group, &steal.action);
        let still_default = keys_equal(&active, &steal.kde_default)
            || owned.is_some_and(|o| keys_equal(&active, o));
        if !still_default {
            continue;
        }
        let mut keys = split_keys(&active);
        let before = keys.len();
        keys.retain(|k| {
            let nk = normalize_key(k);
            !steal.remove.iter().any(|r| normalize_key(r) == nk)
        });
        if keys.len() != before {
            let line = match current {
                Some(v) => ShortcutLine::parse(&v),
                None => ShortcutLine {
                    active: steal.kde_default.clone(),
                    default: steal.kde_default.clone(),
                    label: steal.action.clone(),
                },
            };
            user.set(
                &steal.group,
                &steal.action,
                &ShortcutLine {
                    active: join_keys(&keys),
                    default: if line.default.is_empty() {
                        steal.kde_default.clone()
                    } else {
                        line.default
                    },
                    label: if line.label.is_empty() {
                        steal.action.clone()
                    } else {
                        line.label
                    },
                }
                .render(),
            );
            report
                .stolen
                .push(format!("{}::{}", steal.group, steal.action));
        }
    }
}

fn apply_bind(
    user: &mut Ini,
    bind: &Bind,
    stamp: &Stamp,
    wanted: &[&Bind],
    report: &mut MergeReport,
) {
    let id = format!("{}::{}", bind.group, bind.action);
    let current = user.get(&bind.group, &bind.action).map(str::to_string);
    let active = active_of(current.as_deref());

    if !active.is_empty() && !may_replace(&active, bind, stamp) {
        report.preserved.push(id);
        return;
    }

    if bind.keys != "none" {
        if let Some(conflict) = colliding_user_action(user, bind, stamp, wanted) {
            report.conflicts.push(format!(
                "{} wants {} but {} holds it",
                id, bind.keys, conflict
            ));
            return;
        }
        clear_colliding_defaults(user, bind, stamp, wanted);
    }

    let default_field = if bind.kde_default.is_empty() {
        bind.keys.clone()
    } else {
        bind.kde_default.clone()
    };
    let label = current
        .as_deref()
        .map(ShortcutLine::parse)
        .map(|l| l.label)
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| bind.label.clone());
    user.set(
        &bind.group,
        &bind.action,
        &ShortcutLine {
            active: bind.keys.clone(),
            default: default_field,
            label,
        }
        .render(),
    );
    report.applied.push(id);
}

fn may_replace(active: &str, bind: &Bind, stamp: &Stamp) -> bool {
    if keys_equal(active, &bind.keys) {
        return true;
    }
    if !bind.kde_default.is_empty() && keys_equal(active, &bind.kde_default) {
        return true;
    }
    if bind.previous.iter().any(|p| keys_equal(active, p)) {
        return true;
    }
    if let Some(owned) = stamp.owned(&bind.group, &bind.action) {
        if keys_equal(active, owned) {
            return true;
        }
    }
    false
}

fn colliding_user_action(
    user: &Ini,
    bind: &Bind,
    stamp: &Stamp,
    wanted: &[&Bind],
) -> Option<String> {
    let want = normalize_keys(&bind.keys);
    if want.is_empty() {
        return None;
    }
    for (group, entries) in &user.groups {
        for (action, value) in entries {
            if group == &bind.group && action == &bind.action {
                continue;
            }
            if wanted
                .iter()
                .any(|b| b.group == *group && b.action == *action)
            {
                continue;
            }
            let active = ShortcutLine::parse(value).active;
            let have = normalize_keys(&active);
            if have.iter().any(|k| want.contains(k)) {
                let kde = wanted
                    .iter()
                    .find(|b| b.group == *group && b.action == *action)
                    .map(|b| b.kde_default.as_str())
                    .unwrap_or("");
                let owned = stamp.owned(group, action);
                let is_default = (!kde.is_empty() && keys_equal(&active, kde))
                    || owned.is_some_and(|o| keys_equal(&active, o));
                if !is_default {
                    return Some(format!("{group}::{action}"));
                }
            }
        }
    }
    None
}

fn clear_colliding_defaults(user: &mut Ini, bind: &Bind, stamp: &Stamp, wanted: &[&Bind]) {
    let want = normalize_keys(&bind.keys);
    let mut updates = Vec::new();
    for (group, entries) in &user.groups {
        for (action, value) in entries {
            if group == &bind.group && action == &bind.action {
                continue;
            }
            let line = ShortcutLine::parse(value);
            let have = split_keys(&line.active);
            if !have.iter().any(|k| want.contains(&normalize_key(k))) {
                continue;
            }
            let owned = stamp.owned(group, action);
            let known_default = wanted
                .iter()
                .find(|b| b.group == *group && b.action == *action);
            let replaceable = owned.is_some_and(|o| keys_equal(&line.active, o))
                || known_default.is_some_and(|b| {
                    keys_equal(&line.active, &b.keys)
                        || (!b.kde_default.is_empty() && keys_equal(&line.active, &b.kde_default))
                        || b.previous.iter().any(|p| keys_equal(&line.active, p))
                })
                || keys_equal(&line.active, &line.default);
            if !replaceable {
                continue;
            }
            let kept: Vec<String> = have
                .into_iter()
                .filter(|k| !want.contains(&normalize_key(k)))
                .collect();
            updates.push((
                group.clone(),
                action.clone(),
                ShortcutLine {
                    active: join_keys(&kept),
                    default: line.default,
                    label: line.label,
                }
                .render(),
            ));
        }
    }
    for (group, action, value) in updates {
        user.set(&group, &action, &value);
    }
}

fn disable_float_layer(
    user: &mut Ini,
    defaults: &Defaults,
    stamp: &Stamp,
    report: &mut MergeReport,
) {
    for bind in defaults.bind.iter().filter(|b| b.layer == "float") {
        disable_if_owned(user, bind, stamp, report);
    }
}

fn disable_tile_layer(
    user: &mut Ini,
    defaults: &Defaults,
    stamp: &Stamp,
    report: &mut MergeReport,
) {
    for bind in defaults.bind.iter().filter(|b| b.layer == "tile") {
        disable_if_owned(user, bind, stamp, report);
    }
}

fn disable_if_owned(user: &mut Ini, bind: &Bind, stamp: &Stamp, report: &mut MergeReport) {
    let current = user.get(&bind.group, &bind.action).map(str::to_string);
    let active = active_of(current.as_deref());
    if active.is_empty() {
        return;
    }
    let owned = stamp.owned(&bind.group, &bind.action);
    let dankos = keys_equal(&active, &bind.keys)
        || owned.is_some_and(|o| keys_equal(&active, o))
        || (!bind.kde_default.is_empty() && keys_equal(&active, &bind.kde_default));
    if !dankos {
        report
            .preserved
            .push(format!("{}::{}", bind.group, bind.action));
        return;
    }
    let line = current
        .as_deref()
        .map(ShortcutLine::parse)
        .unwrap_or(ShortcutLine {
            active: bind.keys.clone(),
            default: bind.kde_default.clone(),
            label: bind.label.clone(),
        });
    user.set(
        &bind.group,
        &bind.action,
        &ShortcutLine {
            active: "none".to_string(),
            default: if line.default.is_empty() {
                bind.kde_default.clone()
            } else {
                line.default
            },
            label: if line.label.is_empty() {
                bind.label.clone()
            } else {
                line.label
            },
        }
        .render(),
    );
}

pub fn emit_shortcut_file(defaults: &Defaults, tiling: bool) -> Ini {
    let mut ini = Ini::default();
    let mut stamp = Stamp::default();
    merge_shortcuts(&mut ini, defaults, &stamp, tiling);
    stamp.version = defaults.version;
    ini
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::Defaults;
    use std::path::PathBuf;

    fn defaults() -> Defaults {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../editions/calamares-iso/archiso-profile/airootfs/usr/share/dankos/keybinds/defaults.toml",
        );
        Defaults::load(&path).expect("defaults.toml")
    }

    #[test]
    fn empty_user_file_receives_dankos_binds() {
        let defaults = defaults();
        let mut user = Ini::default();
        let stamp = Stamp::default();
        let report = merge_shortcuts(&mut user, &defaults, &stamp, false);
        assert!(report.applied.iter().any(|a| a == "kwin::Window Close"));
        let close = user.get("kwin", "Window Close").unwrap();
        assert!(close.starts_with("Meta+Q\tMeta+W") || close.starts_with("Meta+Q"));
        assert_eq!(
            ShortcutLine::parse(user.get("org.kde.krunner.desktop", "_launch").unwrap()).active,
            "Meta+Space\tAlt+Space"
        );
        assert_eq!(
            ShortcutLine::parse(
                user.get("dankos-keybinds-overlay.desktop", "_launch")
                    .unwrap()
            )
            .active,
            "Meta+K"
        );
        assert!(
            user.get("kwin", "KrohnkiteFocusLeft").is_none()
                || ShortcutLine::parse(user.get("kwin", "KrohnkiteFocusLeft").unwrap()).active
                    == "none"
        );
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "Switch Window Left").unwrap()).active,
            "Meta+Left"
        );
    }

    #[test]
    fn tiling_on_uses_krohnkite_directional_binds() {
        let defaults = defaults();
        let mut user = Ini::default();
        merge_shortcuts(&mut user, &defaults, &Stamp::default(), true);
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "KrohnkiteFocusLeft").unwrap()).active,
            "Meta+Left"
        );
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "KrohnkiteToggleFloat").unwrap()).active,
            "Meta+T"
        );
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "KrohnkiteFocusRight").unwrap()).active,
            "Meta+Right"
        );
        let float_focus = user
            .get("kwin", "Switch Window Left")
            .map(ShortcutLine::parse);
        assert!(float_focus.is_none() || float_focus.unwrap().active == "none");
    }

    #[test]
    fn preserves_user_changed_bind() {
        let defaults = defaults();
        let mut user = Ini::parse("[kwin]\nWindow Close=Meta+C,Alt+F4,Close Window\n");
        let report = merge_shortcuts(&mut user, &defaults, &Stamp::default(), false);
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "Window Close").unwrap()).active,
            "Meta+C"
        );
        assert!(report.preserved.iter().any(|p| p == "kwin::Window Close"));
    }

    #[test]
    fn upgrades_previous_dankos_default() {
        let defaults = defaults();
        let mut user = Ini::parse("[kwin]\nWindow Close=Meta+Q,Alt+F4,Close Window\n");
        merge_shortcuts(&mut user, &defaults, &Stamp::default(), false);
        let active = ShortcutLine::parse(user.get("kwin", "Window Close").unwrap()).active;
        assert!(active.contains("Meta+Q"));
        assert!(active.contains("Meta+W"));
    }

    #[test]
    fn preserves_deliberate_none() {
        let defaults = defaults();
        let mut user = Ini::parse("[kwin]\nWindow Close=none,Alt+F4,Close Window\n");
        merge_shortcuts(&mut user, &defaults, &Stamp::default(), false);
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "Window Close").unwrap()).active,
            "none"
        );
    }

    #[test]
    fn skips_bind_when_user_action_holds_the_key() {
        let defaults = defaults();
        let mut user = Ini::parse("[kwin]\nWindow Minimize=Meta+K,Meta+PgDown,Minimize Window\n");
        let report = merge_shortcuts(&mut user, &defaults, &Stamp::default(), false);
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "Window Minimize").unwrap()).active,
            "Meta+K"
        );
        assert!(report.conflicts.iter().any(|c| c.contains("Meta+K")));
        assert!(user
            .get("dankos-keybinds-overlay.desktop", "_launch")
            .is_none());
    }

    #[test]
    fn steals_kde_quick_tile_default_for_focus() {
        let defaults = defaults();
        let mut user = Ini::parse(
            "[kwin]\nWindow Quick Tile Left=Meta+Left,Meta+Left,Quick Tile Window to the Left\n",
        );
        let report = merge_shortcuts(&mut user, &defaults, &Stamp::default(), false);
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "Window Quick Tile Left").unwrap()).active,
            "none"
        );
        assert!(report.stolen.iter().any(|s| s.contains("Quick Tile Left")));
        assert_eq!(
            ShortcutLine::parse(user.get("kwin", "Switch Window Left").unwrap()).active,
            "Meta+Left"
        );
    }

    #[test]
    fn repeated_migration_is_idempotent() {
        let defaults = defaults();
        let mut user = Ini::default();
        let mut stamp = Stamp::default();
        let first = merge_shortcuts(&mut user, &defaults, &stamp, false);
        for id in &first.applied {
            if let Some((g, a)) = id.split_once("::") {
                if let Some(v) = user.get(g, a) {
                    stamp.record(g, a, &ShortcutLine::parse(v).active);
                }
            }
        }
        stamp.version = defaults.version;
        let snapshot = user.render();
        merge_shortcuts(&mut user, &defaults, &stamp, false);
        assert_eq!(user.render(), snapshot);
    }

    #[test]
    fn stamp_owned_bind_updates_when_defaults_change() {
        let defaults = defaults();
        let mut user = Ini::parse("[kwin]\nWindow Close=Meta+Q,Alt+F4,Close Window\n");
        let mut stamp = Stamp::default();
        stamp.record("kwin", "Window Close", "Meta+Q");
        merge_shortcuts(&mut user, &defaults, &stamp, false);
        let active = ShortcutLine::parse(user.get("kwin", "Window Close").unwrap()).active;
        assert!(active.contains("Meta+W"));
    }
}
