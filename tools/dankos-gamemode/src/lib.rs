use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const GAME_SESSION: &str = "dankos-gamemode";
pub const PLASMA_SESSION: &str = "plasma";
pub const CINNAMON_WAYLAND_SESSION: &str = "cinnamon-wayland";
pub const CINNAMON_X11_SESSION: &str = "cinnamon";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuKind {
    Nvidia,
    NvidiaHybrid,
    Amd,
    Intel,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Launch { nested: bool },
    Session,
    Nested,
    Return,
    Select(String),
    ApplySession { session: String, uid: Option<u32> },
    Help,
}

pub const MIN_DESKTOP_UID: u32 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopUser {
    pub name: String,
    pub uid: u32,
}

pub struct UserResolveInput<'a> {
    pub explicit_uid: Option<u32>,
    pub pkexec_uid: Option<&'a str>,
    pub sudo_uid: Option<&'a str>,
    pub sudo_user: Option<&'a str>,
    pub user: Option<&'a str>,
    pub logname: Option<&'a str>,
    pub passwd: &'a str,
}

pub fn parse_args(argv0: &str, args: &[String]) -> Result<Action, String> {
    let name = Path::new(argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(argv0);
    match name {
        "dankos-gamemode-session" | "dankos-gaming-mode" => return Ok(Action::Session),
        "dankos-return-to-desktop" => return Ok(Action::Return),
        "os-session-select" => {
            let target = args.first().map(String::as_str).unwrap_or("plasma");
            return Ok(Action::Select(target.to_string()));
        }
        _ => {}
    }
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(Action::Help);
    }
    if args.is_empty() {
        return Ok(Action::Launch { nested: false });
    }
    match args[0].as_str() {
        "--nested" | "nested" => Ok(Action::Nested),
        "session" => Ok(Action::Session),
        "return" => Ok(Action::Return),
        "select" => {
            let target = args.get(1).map(String::as_str).unwrap_or("plasma");
            Ok(Action::Select(target.to_string()))
        }
        "apply-session" => {
            let target = args
                .get(1)
                .ok_or_else(|| "apply-session needs a session name".to_string())?;
            let uid = match args.get(2) {
                Some(raw) => Some(
                    raw.parse::<u32>()
                        .map_err(|_| format!("apply-session uid '{raw}' is not a valid uid"))?,
                ),
                None => None,
            };
            Ok(Action::ApplySession {
                session: target.clone(),
                uid,
            })
        }
        other => Err(format!("unknown argument '{other}'")),
    }
}

pub fn desktop_session(root: &Path) -> &'static str {
    if root.join("usr/bin/cinnamon").exists() || root.join("usr/bin/cinnamon-session").exists() {
        if root
            .join("usr/share/wayland-sessions/cinnamon-wayland.desktop")
            .exists()
        {
            CINNAMON_WAYLAND_SESSION
        } else {
            CINNAMON_X11_SESSION
        }
    } else {
        PLASMA_SESSION
    }
}

pub fn resolve_select_target(root: &Path, target: &str) -> String {
    match target {
        "gamescope" | "gamemode" | "game-mode" | "game" => GAME_SESSION.to_string(),
        "plasma" | "plasma-wayland" | "plasmawayland" | "desktop" | "kde" => {
            desktop_session(root).to_string()
        }
        "cinnamon" | "cinnamon-wayland" => desktop_session(root).to_string(),
        other => other.to_string(),
    }
}

pub fn detect_gpu(sys_pci: &Path) -> GpuKind {
    let mut nvidia = false;
    let mut amd = false;
    let mut intel = false;
    let Ok(entries) = fs::read_dir(sys_pci) else {
        return GpuKind::Other;
    };
    for entry in entries.flatten() {
        let vendor_path = entry.path().join("vendor");
        let class_path = entry.path().join("class");
        let Ok(class) = fs::read_to_string(&class_path) else {
            continue;
        };
        if !class.trim().starts_with("0x03") {
            continue;
        }
        let Ok(vendor) = fs::read_to_string(&vendor_path) else {
            continue;
        };
        match vendor.trim() {
            "0x10de" => nvidia = true,
            "0x1002" => amd = true,
            "0x8086" => intel = true,
            _ => {}
        }
    }
    match (nvidia, amd, intel) {
        (true, true, _) | (true, false, true) => GpuKind::NvidiaHybrid,
        (true, false, false) => GpuKind::Nvidia,
        (false, true, _) => GpuKind::Amd,
        (false, false, true) => GpuKind::Intel,
        _ => GpuKind::Other,
    }
}

pub fn nvidia_modeset_enabled(sys_module: &Path) -> bool {
    fs::read_to_string(sys_module.join("nvidia_drm/parameters/modeset"))
        .map(|s| s.trim().starts_with('Y'))
        .unwrap_or(false)
}

pub fn gamescope_env(gpu: GpuKind, modeset: bool) -> Vec<(String, String)> {
    let mut env = vec![
        ("SDL_VIDEO_MINIMIZE_ON_FOCUS_LOSS".into(), "0".into()),
        ("QT_QPA_PLATFORM".into(), "xcb".into()),
    ];
    match gpu {
        GpuKind::Nvidia | GpuKind::NvidiaHybrid => {
            env.push(("STEAM_DISABLE_GPU_BLOCKLIST".into(), "1".into()));
            env.push(("WEBKIT_DISABLE_COMPOSITING_MODE".into(), "1".into()));
            if gpu == GpuKind::Nvidia {
                env.push(("__GLX_VENDOR_LIBRARY_NAME".into(), "nvidia".into()));
            }
            if !modeset {
                env.push(("DANKOS_NVIDIA_MODESET_MISSING".into(), "1".into()));
            }
        }
        GpuKind::Amd => {
            env.push(("AMD_VULKAN_ICD".into(), "RADV".into()));
        }
        GpuKind::Intel | GpuKind::Other => {}
    }
    env
}

pub fn sddm_next_session_conf(user: &str, session: &str) -> String {
    format!("[Autologin]\nUser={user}\nSession={session}\nRelogin=true\n")
}

pub fn lightdm_next_session_conf(user: &str, session: &str) -> String {
    format!(
        "[Seat:*]\nautologin-user={user}\nautologin-user-timeout=0\nautologin-session={session}\nuser-session={session}\n"
    )
}

pub fn session_conf_path(root: &Path, dm: DisplayManager) -> PathBuf {
    match dm {
        DisplayManager::Sddm => root.join("etc/sddm.conf.d/zz-dankos-next-session.conf"),
        DisplayManager::Lightdm => {
            root.join("etc/lightdm/lightdm.conf.d/99-dankos-next-session.conf")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayManager {
    Sddm,
    Lightdm,
}

pub fn detect_display_manager(root: &Path) -> DisplayManager {
    let lightdm = root.join("etc/lightdm").exists() || root.join("usr/bin/lightdm").exists();
    if lightdm && !root.join("usr/bin/sddm").exists() {
        DisplayManager::Lightdm
    } else {
        DisplayManager::Sddm
    }
}

pub fn passwd_name_for_uid(passwd: &str, uid: u32) -> Option<String> {
    for line in passwd.lines() {
        let mut parts = line.split(':');
        let Some(name) = parts.next() else {
            continue;
        };
        let _ = parts.next();
        let Some(id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
            continue;
        };
        if id == uid {
            return Some(name.to_string());
        }
    }
    None
}

pub fn passwd_uid_for_name(passwd: &str, name: &str) -> Option<u32> {
    for line in passwd.lines() {
        let mut parts = line.split(':');
        let Some(entry) = parts.next() else {
            continue;
        };
        let _ = parts.next();
        let Some(id) = parts.next().and_then(|v| v.parse::<u32>().ok()) else {
            continue;
        };
        if entry == name {
            return Some(id);
        }
    }
    None
}

pub fn autologin_user_allowed(name: &str, uid: u32) -> bool {
    uid >= MIN_DESKTOP_UID && !name.is_empty() && name != "root"
}

fn parse_uid_field(raw: &str, label: &str) -> Result<u32, String> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| format!("{label} '{raw}' is not a valid uid"))
}

fn lookup_named_user(passwd: &str, name: &str) -> Result<DesktopUser, String> {
    let uid = passwd_uid_for_name(passwd, name)
        .ok_or_else(|| format!("user '{name}' is not in the password database"))?;
    Ok(DesktopUser {
        name: name.to_string(),
        uid,
    })
}

fn lookup_uid_user(passwd: &str, uid: u32) -> Result<DesktopUser, String> {
    let name = passwd_name_for_uid(passwd, uid)
        .ok_or_else(|| format!("uid {uid} is not in the password database"))?;
    Ok(DesktopUser { name, uid })
}

fn refuse_system_account(user: &DesktopUser) -> Result<DesktopUser, String> {
    if autologin_user_allowed(&user.name, user.uid) {
        Ok(user.clone())
    } else {
        Err(format!(
            "refusing autologin for system account {} (uid {})",
            user.name, user.uid
        ))
    }
}

pub fn resolve_desktop_user(input: &UserResolveInput<'_>) -> Result<DesktopUser, String> {
    let pkexec_uid = match input.pkexec_uid {
        Some(raw) if !raw.trim().is_empty() => Some(parse_uid_field(raw, "PKEXEC_UID")?),
        _ => None,
    };
    let sudo_uid = match input.sudo_uid {
        Some(raw) if !raw.trim().is_empty() => Some(parse_uid_field(raw, "SUDO_UID")?),
        _ => None,
    };

    let resolved = if let Some(uid) = input.explicit_uid {
        if let Some(expected) = pkexec_uid {
            if uid != expected {
                return Err(format!(
                    "apply-session uid {uid} does not match PKEXEC_UID {expected}"
                ));
            }
        }
        if let Some(expected) = sudo_uid {
            if uid != expected {
                return Err(format!(
                    "apply-session uid {uid} does not match SUDO_UID {expected}"
                ));
            }
        }
        lookup_uid_user(input.passwd, uid)?
    } else if let Some(uid) = pkexec_uid {
        lookup_uid_user(input.passwd, uid)?
    } else if let Some(uid) = sudo_uid {
        lookup_uid_user(input.passwd, uid)?
    } else if let Some(name) = input.sudo_user.filter(|s| !s.is_empty()) {
        lookup_named_user(input.passwd, name)?
    } else if let Some(name) = input.user.filter(|s| !s.is_empty()) {
        lookup_named_user(input.passwd, name)?
    } else if let Some(name) = input.logname.filter(|s| !s.is_empty()) {
        lookup_named_user(input.passwd, name)?
    } else {
        return Err("could not resolve the desktop user for autologin".to_string());
    };

    refuse_system_account(&resolved)
}

pub fn resolve_desktop_user_from_process(explicit_uid: Option<u32>) -> Result<DesktopUser, String> {
    let passwd = fs::read_to_string("/etc/passwd").unwrap_or_default();
    let pkexec_uid = env::var("PKEXEC_UID").ok();
    let sudo_uid = env::var("SUDO_UID").ok();
    let sudo_user = env::var("SUDO_USER").ok();
    let user = env::var("USER").ok();
    let logname = env::var("LOGNAME").ok();
    resolve_desktop_user(&UserResolveInput {
        explicit_uid,
        pkexec_uid: pkexec_uid.as_deref(),
        sudo_uid: sudo_uid.as_deref(),
        sudo_user: sudo_user.as_deref(),
        user: user.as_deref(),
        logname: logname.as_deref(),
        passwd: &passwd,
    })
}

pub fn write_next_session(root: &Path, user: &str, session: &str) -> io::Result<PathBuf> {
    if user.is_empty() || user == "root" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("refusing autologin for system account {user}"),
        ));
    }
    if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
        if let Some(uid) = passwd_uid_for_name(&passwd, user) {
            if !autologin_user_allowed(user, uid) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("refusing autologin for system account {user} (uid {uid})"),
                ));
            }
        }
    }
    let dm = detect_display_manager(root);
    let path = session_conf_path(root, dm);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = match dm {
        DisplayManager::Sddm => sddm_next_session_conf(user, session),
        DisplayManager::Lightdm => lightdm_next_session_conf(user, session),
    };
    fs::write(&path, body)?;
    Ok(path)
}

pub fn clear_next_session(root: &Path) {
    let _ = fs::remove_file(session_conf_path(root, DisplayManager::Sddm));
    let _ = fs::remove_file(session_conf_path(root, DisplayManager::Lightdm));
}

pub fn help_text() -> &'static str {
    "Usage: dankos-gamemode [--nested|session|return|select TARGET|apply-session TARGET [UID]]\n\nDedicated Steam Game Mode uses gamescope and Steam Big Picture.\nSteam Switch to Desktop returns to the edition Wayland desktop.\nFallback: dankos-gamemode return\n"
}

fn log(msg: &str) {
    let _ = writeln!(io::stderr(), "dankos-gamemode: {msg}");
}

fn command_exists(name: &str) -> bool {
    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

fn notify(summary: &str, body: &str) {
    if command_exists("notify-send") {
        let _ = Command::new("notify-send")
            .args(["DankOS Game Mode", &format!("{summary}: {body}")])
            .status();
    }
}

fn apply_env(pairs: &[(String, String)]) {
    for (k, v) in pairs {
        env::set_var(k, v);
    }
}

fn load_handheld_env(root: &Path) {
    let path = root.join("etc/dankos/handheld.conf");
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k.chars()
                .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
            {
                env::set_var(k, v);
            }
        }
    }
}

fn start_optional_scheduler() {
    let enabled = Path::new("/etc/dankos/performance.enabled").exists()
        || Path::new("/usr/lib/sysctl.d/90-dankos-performance.conf").exists();
    if !enabled {
        return;
    }
    if command_exists("scx_lavd") && Path::new("/sys/kernel/sched_ext").exists() {
        let _ = Command::new("scx_lavd").stdin(Stdio::null()).spawn();
    }
}

fn stop_optional_scheduler() {
    let _ = Command::new("pkill").args(["-x", "scx_lavd"]).status();
}

fn run_gamescope_session() -> i32 {
    if command_exists("gamescope-session-plus") {
        log("starting gamescope-session-plus steam");
        return Command::new("gamescope-session-plus")
            .arg("steam")
            .status()
            .ok()
            .and_then(|s| s.code())
            .unwrap_or(1);
    }
    if !command_exists("gamescope") {
        log("gamescope is not installed");
        return 1;
    }
    let mut cmd = Command::new("gamescope");
    cmd.args(["-e", "--steam", "--", "steam", "-gamepadui", "-steamos3"]);
    log("starting gamescope Steam Big Picture");
    cmd.status().ok().and_then(|s| s.code()).unwrap_or(1)
}

fn shutdown_steam() {
    if command_exists("steam") {
        let _ = Command::new("steam").arg("-shutdown").status();
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let running = Command::new("pgrep")
            .args(["-x", "steam"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !running {
            break;
        }
        thread::sleep(Duration::from_secs(1));
    }
    let _ = Command::new("pkill")
        .args(["-TERM", "-x", "gamescope"])
        .status();
}

fn end_graphical_session() {
    if command_exists("qdbus6") {
        let _ = Command::new("qdbus6")
            .args(["org.kde.ksmserver", "/KSMServer", "logout", "0", "0", "0"])
            .status();
    }
    if command_exists("cinnamon-session-quit") {
        let _ = Command::new("cinnamon-session-quit")
            .args(["--logout", "--no-prompt"])
            .status();
    }
    if let Ok(session) = env::var("XDG_SESSION_ID") {
        let _ = Command::new("loginctl")
            .args(["terminate-session", &session])
            .status();
    }
}

fn apply_session_now(session: &str, explicit_uid: Option<u32>) -> i32 {
    let user = match resolve_desktop_user_from_process(explicit_uid) {
        Ok(user) => user,
        Err(err) => {
            log(&err);
            return 1;
        }
    };
    match write_next_session(Path::new("/"), &user.name, session) {
        Ok(path) => {
            log(&format!("wrote {} for {}", path.display(), user.name));
            0
        }
        Err(err) => {
            log(&format!("could not write next session: {err}"));
            1
        }
    }
}

fn elevate_apply_session(session: &str) -> i32 {
    if libc_geteuid() == 0 {
        return apply_session_now(session, None);
    }
    let uid = libc_getuid().to_string();
    let exe =
        env::current_exe().unwrap_or_else(|_| PathBuf::from("/usr/lib/dankos/dankos-gamemode"));
    let status = if command_exists("pkexec") {
        Command::new("pkexec")
            .arg(exe)
            .args(["apply-session", session, &uid])
            .status()
    } else {
        Command::new("sudo")
            .arg(exe)
            .args(["apply-session", session, &uid])
            .status()
    };
    status.ok().and_then(|s| s.code()).unwrap_or(1)
}

fn libc_status_uid(index: usize) -> u32 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(index))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(1)
}

fn libc_getuid() -> u32 {
    libc_status_uid(1)
}

fn libc_geteuid() -> u32 {
    libc_status_uid(2)
}

fn gamescope_available() -> bool {
    command_exists("gamescope-session-plus") || command_exists("gamescope")
}

fn switch_to_session(session: &str) -> i32 {
    notify(
        "Switching session",
        "Save open work. The desktop session will end.",
    );
    let code = elevate_apply_session(session);
    if code != 0 {
        return code;
    }
    end_graphical_session();
    0
}

pub fn run(argv0: &str, args: &[String]) -> i32 {
    let action = match parse_args(argv0, args) {
        Ok(action) => action,
        Err(err) => {
            log(&err);
            eprint!("{}", help_text());
            return 2;
        }
    };
    let root = Path::new("/");
    match action {
        Action::Help => {
            print!("{}", help_text());
            0
        }
        Action::ApplySession { session, uid } => apply_session_now(&session, uid),
        Action::Select(target) => {
            let resolved = resolve_select_target(root, &target);
            if resolved == GAME_SESSION {
                run("dankos-gamemode", &["session".into()])
            } else {
                run("dankos-gamemode", &["return".into()])
            }
        }
        Action::Return => {
            shutdown_steam();
            stop_optional_scheduler();
            let desktop = desktop_session(root);
            if elevate_apply_session(desktop) != 0 && libc_geteuid() == 0 {
                clear_next_session(root);
            }
            0
        }
        Action::Nested | Action::Launch { nested: true } => run_nested(),
        Action::Launch { nested: false } => {
            if env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some() {
                log("already running inside Game Mode");
                return 0;
            }
            switch_to_session(GAME_SESSION)
        }
        Action::Session => run_dedicated_session(),
    }
}

fn run_nested() -> i32 {
    if !command_exists("steam") {
        log("steam is not installed");
        notify("Steam missing", "Install Steam to use Game Mode.");
        return 1;
    }
    apply_runtime_env();
    start_optional_scheduler();
    let status = run_gamescope_session();
    stop_optional_scheduler();
    status
}

fn apply_runtime_env() {
    let gpu = detect_gpu(Path::new("/sys/bus/pci/devices"));
    let modeset = nvidia_modeset_enabled(Path::new("/sys/module"));
    apply_env(&gamescope_env(gpu, modeset));
    load_handheld_env(Path::new("/"));
    if matches!(gpu, GpuKind::Nvidia | GpuKind::NvidiaHybrid) && !modeset {
        log("nvidia-drm modeset is off; Game Mode needs nvidia_drm.modeset=1");
    }
}

fn run_dedicated_session() -> i32 {
    clear_next_session(Path::new("/"));
    if !command_exists("steam") {
        log("steam is not installed; returning to desktop");
        let _ = elevate_apply_session(desktop_session(Path::new("/")));
        return 1;
    }
    if !gamescope_available() {
        log("gamescope is not installed; returning to desktop");
        let _ = elevate_apply_session(desktop_session(Path::new("/")));
        return 1;
    }
    apply_runtime_env();
    start_optional_scheduler();
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let status = run_gamescope_session();
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .saturating_sub(started);
    stop_optional_scheduler();
    if status != 0 || elapsed < Duration::from_secs(8) {
        log("Game Mode exited quickly or with an error; returning to desktop");
        notify(
            "Game Mode ended",
            "See ~/.local/state/dankos/gamemode-session.log",
        );
    }
    let desktop = desktop_session(Path::new("/"));
    if elevate_apply_session(desktop) != 0 {
        clear_next_session(Path::new("/"));
    }
    if command_exists("startplasma-wayland") && desktop == PLASMA_SESSION {
        let plasma = Command::new("pgrep")
            .args(["-x", "plasmashell"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !plasma {
            let _ = Command::new("startplasma-wayland").status();
        }
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("dankos-gamemode-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn argv0_session_aliases_map_to_dedicated_session() {
        assert_eq!(
            parse_args("dankos-gamemode-session", &[]).unwrap(),
            Action::Session
        );
        assert_eq!(
            parse_args("/usr/local/bin/dankos-gaming-mode", &[]).unwrap(),
            Action::Session
        );
        assert_eq!(
            parse_args("dankos-return-to-desktop", &[]).unwrap(),
            Action::Return
        );
        assert_eq!(
            parse_args("os-session-select", &["plasma".into()]).unwrap(),
            Action::Select("plasma".into())
        );
    }

    #[test]
    fn taskbar_launch_defaults_to_dedicated_session() {
        assert_eq!(
            parse_args("dankos-gamemode", &[]).unwrap(),
            Action::Launch { nested: false }
        );
        assert_eq!(
            parse_args("dankos-gamemode", &["--nested".into()]).unwrap(),
            Action::Nested
        );
    }

    #[test]
    fn plasma_is_default_desktop_when_cinnamon_is_absent() {
        let root = tmp();
        assert_eq!(desktop_session(&root), PLASMA_SESSION);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn cinnamon_prefers_wayland_session_when_present() {
        let root = tmp();
        fs::create_dir_all(root.join("usr/bin")).unwrap();
        fs::write(root.join("usr/bin/cinnamon"), "").unwrap();
        fs::create_dir_all(root.join("usr/share/wayland-sessions")).unwrap();
        fs::write(
            root.join("usr/share/wayland-sessions/cinnamon-wayland.desktop"),
            "",
        )
        .unwrap();
        assert_eq!(desktop_session(&root), CINNAMON_WAYLAND_SESSION);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn steam_switch_to_desktop_resolves_to_edition_session() {
        let root = tmp();
        assert_eq!(resolve_select_target(&root, "plasma"), PLASMA_SESSION);
        assert_eq!(resolve_select_target(&root, "gamescope"), GAME_SESSION);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn hybrid_nvidia_does_not_force_glx_onto_nvidia() {
        let env = gamescope_env(GpuKind::NvidiaHybrid, true);
        assert!(env.iter().any(|(k, _)| k == "STEAM_DISABLE_GPU_BLOCKLIST"));
        assert!(!env.iter().any(|(k, _)| k == "__GLX_VENDOR_LIBRARY_NAME"));
        let dedicated = gamescope_env(GpuKind::Nvidia, true);
        assert!(dedicated
            .iter()
            .any(|(k, v)| k == "__GLX_VENDOR_LIBRARY_NAME" && v == "nvidia"));
    }

    #[test]
    fn detects_nvidia_amd_and_intel_pci_vendors() {
        let root = tmp();
        let pci = root.join("pci");
        for (id, vendor, class) in [
            ("0000:01:00.0", "0x10de\n", "0x030000\n"),
            ("0000:00:02.0", "0x8086\n", "0x030000\n"),
        ] {
            let dev = pci.join(id);
            fs::create_dir_all(&dev).unwrap();
            fs::write(dev.join("vendor"), vendor).unwrap();
            fs::write(dev.join("class"), class).unwrap();
        }
        assert_eq!(detect_gpu(&pci), GpuKind::NvidiaHybrid);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn writes_sddm_and_lightdm_next_session_files() {
        let root = tmp();
        fs::create_dir_all(root.join("usr/bin")).unwrap();
        fs::write(root.join("usr/bin/sddm"), "").unwrap();
        let path = write_next_session(&root, "matt", GAME_SESSION).unwrap();
        let text = fs::read_to_string(path).unwrap();
        assert!(text.contains("Session=dankos-gamemode"));
        assert!(text.contains("Relogin=true"));

        let root2 = tmp();
        fs::create_dir_all(root2.join("etc/lightdm")).unwrap();
        fs::create_dir_all(root2.join("usr/bin")).unwrap();
        fs::write(root2.join("usr/bin/lightdm"), "").unwrap();
        let path = write_next_session(&root2, "matt", CINNAMON_WAYLAND_SESSION).unwrap();
        let text = fs::read_to_string(path).unwrap();
        assert!(text.contains("autologin-session=cinnamon-wayland"));
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(root2);
    }

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\nbin:x:1:1:bin:/bin:/sbin/nologin\nmatt:x:1000:1000:Matt:/home/matt:/bin/bash\nliveuser:x:1000:1000:Live:/home/liveuser:/bin/bash\n";

    fn resolve(
        explicit_uid: Option<u32>,
        pkexec_uid: Option<&str>,
        sudo_uid: Option<&str>,
        sudo_user: Option<&str>,
        user: Option<&str>,
        logname: Option<&str>,
    ) -> Result<DesktopUser, String> {
        resolve_desktop_user(&UserResolveInput {
            explicit_uid,
            pkexec_uid,
            sudo_uid,
            sudo_user,
            user,
            logname,
            passwd: PASSWD,
        })
    }

    #[test]
    fn pkexec_uid_resolves_the_desktop_user() {
        let user = resolve(None, Some("1000"), None, None, Some("root"), Some("root")).unwrap();
        assert_eq!(user.name, "matt");
        assert_eq!(user.uid, 1000);
    }

    #[test]
    fn sudo_user_is_the_fallback_when_pkexec_uid_is_absent() {
        let user = resolve(None, None, None, Some("matt"), Some("root"), Some("root")).unwrap();
        assert_eq!(user.name, "matt");
        assert_eq!(user.uid, 1000);
    }

    #[test]
    fn sudo_uid_is_preferred_over_sudo_user_and_root_env() {
        let user = resolve(
            None,
            None,
            Some("1000"),
            Some("matt"),
            Some("root"),
            Some("root"),
        )
        .unwrap();
        assert_eq!(user.name, "matt");
    }

    #[test]
    fn explicit_uid_must_match_pkexec_uid() {
        let err = resolve(Some(1000), Some("0"), None, None, Some("root"), None).unwrap_err();
        assert!(err.contains("does not match PKEXEC_UID"));
    }

    #[test]
    fn refuses_root_and_system_accounts() {
        let root = resolve(None, Some("0"), None, None, Some("root"), Some("root")).unwrap_err();
        assert!(root.contains("refusing autologin"));
        let system = resolve(None, None, None, None, Some("bin"), None).unwrap_err();
        assert!(system.contains("refusing autologin"));
        let named_root = resolve(None, None, None, Some("root"), Some("root"), None).unwrap_err();
        assert!(named_root.contains("refusing autologin"));
    }

    #[test]
    fn written_next_session_contains_the_real_user() {
        let user = resolve(
            Some(1000),
            Some("1000"),
            None,
            None,
            Some("root"),
            Some("root"),
        )
        .unwrap();
        let root = tmp();
        fs::create_dir_all(root.join("usr/bin")).unwrap();
        fs::write(root.join("usr/bin/sddm"), "").unwrap();
        let path = write_next_session(&root, &user.name, GAME_SESSION).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("User=matt"));
        assert!(!text.contains("User=root"));
        let refused = write_next_session(&root, "root", GAME_SESSION).unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::InvalidInput);
        let leftover = fs::read_to_string(&path).unwrap();
        assert!(leftover.contains("User=matt"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_session_accepts_an_optional_uid() {
        assert_eq!(
            parse_args(
                "dankos-gamemode",
                &["apply-session".into(), "plasma".into(), "1000".into()]
            )
            .unwrap(),
            Action::ApplySession {
                session: "plasma".into(),
                uid: Some(1000)
            }
        );
    }

    #[test]
    fn clear_next_session_removes_sddm_and_lightdm_drop_ins() {
        let root = tmp();
        fs::create_dir_all(root.join("usr/bin")).unwrap();
        fs::write(root.join("usr/bin/sddm"), "").unwrap();
        let path = write_next_session(&root, "matt", GAME_SESSION).unwrap();
        assert!(path.exists());
        clear_next_session(&root);
        assert!(!path.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn nvidia_modeset_reads_sysfs() {
        let root = tmp();
        fs::create_dir_all(root.join("nvidia_drm/parameters")).unwrap();
        fs::write(root.join("nvidia_drm/parameters/modeset"), "Y\n").unwrap();
        assert!(nvidia_modeset_enabled(&root));
        fs::write(root.join("nvidia_drm/parameters/modeset"), "N\n").unwrap();
        assert!(!nvidia_modeset_enabled(&root));
        let _ = fs::remove_dir_all(root);
    }
}
