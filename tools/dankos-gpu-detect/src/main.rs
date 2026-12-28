use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GpuProfile {
    Nvidia,
    NvidiaOptimus,
    NvidiaAmdHybrid,
    Amd,
    Intel,
    Vm,
    Generic,
}

impl GpuProfile {
    fn as_str(self) -> &'static str {
        match self {
            GpuProfile::Nvidia => "nvidia",
            GpuProfile::NvidiaOptimus => "nvidia-optimus",
            GpuProfile::NvidiaAmdHybrid => "nvidia-amd-hybrid",
            GpuProfile::Amd => "amd",
            GpuProfile::Intel => "intel",
            GpuProfile::Vm => "vm",
            GpuProfile::Generic => "generic",
        }
    }

    fn cmdline(self) -> &'static str {
        match self {
            GpuProfile::Nvidia => "nvidia_drm.modeset=1 nvidia_drm.fbdev=1",
            GpuProfile::NvidiaOptimus => "i915.modeset=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1",
            GpuProfile::NvidiaAmdHybrid => "amdgpu.modeset=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1",
            GpuProfile::Amd => "amdgpu.modeset=1",
            GpuProfile::Intel => "i915.modeset=1",
            GpuProfile::Vm | GpuProfile::Generic => "",
        }
    }

    fn modprobe_conf(self) -> &'static str {
        match self {
            GpuProfile::Nvidia | GpuProfile::NvidiaOptimus | GpuProfile::NvidiaAmdHybrid => {
                "options nvidia_drm modeset=1 fbdev=1
blacklist nouveau
"
            }
            GpuProfile::Amd | GpuProfile::Intel | GpuProfile::Vm | GpuProfile::Generic => {
                "blacklist nvidia
blacklist nvidia_modeset
blacklist nvidia_uvm
blacklist nvidia_drm
"
            }
        }
    }

    fn env_conf(self) -> Option<&'static str> {
        match self {
            GpuProfile::Nvidia => Some("LIBVA_DRIVER_NAME=nvidia
NVD_BACKEND=direct
"),
            GpuProfile::NvidiaOptimus => None,
            GpuProfile::NvidiaAmdHybrid | GpuProfile::Amd => Some("AMD_VULKAN_ICD=RADV
"),
            GpuProfile::Intel => Some("LIBVA_DRIVER_NAME=iHD
"),
            GpuProfile::Vm | GpuProfile::Generic => None,
        }
    }

    fn immutable_stream(self) -> &'static str {
        match self {
            GpuProfile::Amd => "dank-os-amd",
            _ => "dank-os-nvidia",
        }
    }
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_ascii_lowercase())
}

fn is_vm_vendor(vendor: &str) -> bool {
    matches!(
        vendor,
        "0x1af4" | "0x1b36" | "0x1234" | "0x15ad" | "0x80ee" | "0x1414"
    )
}

fn detect_profile(sysfs_root: &Path) -> GpuProfile {
    let pci_dir = sysfs_root.join("bus/pci/devices");
    let entries = match fs::read_dir(&pci_dir) {
        Ok(e) => e,
        Err(_) => return GpuProfile::Generic,
    };

    let mut has_nvidia = false;
    let mut has_amd = false;
    let mut has_intel = false;
    let mut has_vm = false;

    for entry in entries.flatten() {
        let dev_path = entry.path();
        let class_val = match read_trimmed(&dev_path.join("class")) {
            Some(c) => c,
            None => continue,
        };
        if !class_val.starts_with("0x03") {
            continue;
        }
        let vendor = match read_trimmed(&dev_path.join("vendor")) {
            Some(v) => v,
            None => continue,
        };
        match vendor.as_str() {
            "0x10de" => has_nvidia = true,
            "0x1002" => has_amd = true,
            "0x8086" => has_intel = true,
            v if is_vm_vendor(v) => has_vm = true,
            _ => {}
        }
    }

    if has_nvidia && has_intel {
        GpuProfile::NvidiaOptimus
    } else if has_nvidia && has_amd {
        GpuProfile::NvidiaAmdHybrid
    } else if has_nvidia {
        GpuProfile::Nvidia
    } else if has_amd {
        GpuProfile::Amd
    } else if has_intel {
        GpuProfile::Intel
    } else if has_vm {
        GpuProfile::Vm
    } else {
        GpuProfile::Generic
    }
}

fn card_index(name: &str) -> Option<u32> {
    name.strip_prefix("card")?.parse::<u32>().ok()
}

fn kwin_drm_devices(sysfs_root: &Path) -> Option<String> {
    let drm_dir = sysfs_root.join("class/drm");
    let mut cards: Vec<(u32, String)> = Vec::new();
    for entry in fs::read_dir(&drm_dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(index) = card_index(&name) {
            cards.push((index, name));
        }
    }
    cards.sort();

    let mut igpu: Vec<String> = Vec::new();
    let mut nvidia: Vec<String> = Vec::new();
    for (_, name) in cards {
        let vendor = match read_trimmed(&drm_dir.join(&name).join("device/vendor")) {
            Some(v) => v,
            None => continue,
        };
        match vendor.as_str() {
            "0x8086" | "0x1002" => igpu.push(name),
            "0x10de" => nvidia.push(name),
            _ => {}
        }
    }

    if igpu.is_empty() || nvidia.is_empty() {
        return None;
    }
    igpu.extend(nvidia);
    let devices: Vec<String> = igpu
        .iter()
        .map(|name| format!("/dev/dri/{}", name))
        .collect();
    Some(format!("KWIN_DRM_DEVICES={}", devices.join(":")))
}

fn invoked_as_generator() -> bool {
    env::args_os()
        .next()
        .map(PathBuf::from)
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .map(|n| n.ends_with("dankos-kwin-drm"))
        .unwrap_or(false)
}

fn apply_profile(profile: GpuProfile, root: &Path, dry_run: bool) -> Result<(), String> {
    let modprobe_dir = root.join("etc/modprobe.d");
    let modprobe_path = modprobe_dir.join("dankos-gpu.conf");
    let legacy_nvidia_modprobe = modprobe_dir.join("dankos-nvidia.conf");
    let dankos_dir = root.join("etc/dankos");
    let cmdline_path = dankos_dir.join("gpu-cmdline");
    let profile_path = dankos_dir.join("gpu-profile");
    let env_dir = root.join("etc/environment.d");
    let env_path = env_dir.join("30-dankos-gpu.conf");

    if dry_run {
        println!("profile={}", profile.as_str());
        println!("cmdline={}", profile.cmdline());
        println!("stream={}", profile.immutable_stream());
        println!("write {}:\n{}", modprobe_path.display(), profile.modprobe_conf());
        if let Some(env_text) = profile.env_conf() {
            println!("write {}:\n{}", env_path.display(), env_text);
        } else {
            println!("remove {}", env_path.display());
        }
        return Ok(());
    }

    fs::create_dir_all(&modprobe_dir).map_err(|e| format!("{}: {}", modprobe_dir.display(), e))?;
    fs::create_dir_all(&dankos_dir).map_err(|e| format!("{}: {}", dankos_dir.display(), e))?;
    fs::create_dir_all(&env_dir).map_err(|e| format!("{}: {}", env_dir.display(), e))?;

    fs::write(&modprobe_path, profile.modprobe_conf())
        .map_err(|e| format!("{}: {}", modprobe_path.display(), e))?;
    if legacy_nvidia_modprobe.exists() {
        let _ = fs::remove_file(&legacy_nvidia_modprobe);
    }

    let cmdline_content = if profile.cmdline().is_empty() {
        String::new()
    } else {
        format!("{}\n", profile.cmdline())
    };
    fs::write(&cmdline_path, cmdline_content)
        .map_err(|e| format!("{}: {}", cmdline_path.display(), e))?;
    fs::write(&profile_path, format!("{}\n", profile.as_str()))
        .map_err(|e| format!("{}: {}", profile_path.display(), e))?;

    if let Some(env_text) = profile.env_conf() {
        fs::write(&env_path, env_text).map_err(|e| format!("{}: {}", env_path.display(), e))?;
    } else if env_path.exists() {
        let _ = fs::remove_file(&env_path);
    }

    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut sysfs_root = PathBuf::from("/sys");
    let mut target_root = PathBuf::from("/");
    let mut do_apply = false;
    let mut dry_run = false;
    let mut only_cmdline = false;
    let mut only_profile = false;
    let mut only_stream = false;
    let mut only_kwin_drm = invoked_as_generator();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--sysfs" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: --sysfs requires a path");
                    process::exit(2);
                }
                sysfs_root = PathBuf::from(&args[i]);
            }
            "--root" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: --root requires a path");
                    process::exit(2);
                }
                target_root = PathBuf::from(&args[i]);
            }
            "--apply" => do_apply = true,
            "--dry-run" => dry_run = true,
            "--cmdline" => only_cmdline = true,
            "--profile" => only_profile = true,
            "--stream" => only_stream = true,
            "--kwin-drm-devices" => only_kwin_drm = true,
            "-h" | "--help" => {
                println!("Usage: dankos-gpu-detect [--sysfs DIR] [--root DIR] [--apply] [--dry-run] [--cmdline] [--profile] [--stream] [--kwin-drm-devices]");
                return;
            }
            other => {
                eprintln!("error: unknown argument: {}", other);
                process::exit(2);
            }
        }
        i += 1;
    }

    if only_kwin_drm {
        if let Some(line) = kwin_drm_devices(&sysfs_root) {
            println!("{}", line);
        }
        return;
    }

    let profile = detect_profile(&sysfs_root);

    if only_cmdline {
        println!("{}", profile.cmdline());
        return;
    }
    if only_profile {
        println!("{}", profile.as_str());
        return;
    }
    if only_stream {
        println!("{}", profile.immutable_stream());
        return;
    }

    if do_apply || dry_run {
        if let Err(err) = apply_profile(profile, &target_root, dry_run) {
            eprintln!("error: {}", err);
            process::exit(1);
        }
        if !dry_run {
            println!("DankOS GPU auto-picker applied profile: {} (cmdline: {})", profile.as_str(), profile.cmdline());
        }
        return;
    }

    println!("profile={}", profile.as_str());
    println!("cmdline={}", profile.cmdline());
    println!("stream={}", profile.immutable_stream());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("dankos-gpu-test-{}-{}", tag, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn add_pci_dev(sysfs: &Path, slot: &str, class: &str, vendor: &str) {
        let dev = sysfs.join("bus/pci/devices").join(slot);
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("class"), format!("{}\n", class)).unwrap();
        fs::write(dev.join("vendor"), format!("{}\n", vendor)).unwrap();
    }

    #[test]
    fn detects_nvidia_desktop() {
        let dir = make_temp_dir("nvidia");
        add_pci_dev(&dir, "0000:01:00.0", "0x030000", "0x10de");
        let p = detect_profile(&dir);
        assert_eq!(p, GpuProfile::Nvidia);
        assert_eq!(p.cmdline(), "nvidia_drm.modeset=1 nvidia_drm.fbdev=1");
        assert!(p.modprobe_conf().contains("options nvidia_drm modeset=1 fbdev=1"));
        assert!(p.modprobe_conf().contains("blacklist nouveau"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_intel_nvidia_optimus() {
        let dir = make_temp_dir("optimus");
        add_pci_dev(&dir, "0000:00:02.0", "0x030000", "0x8086");
        add_pci_dev(&dir, "0000:01:00.0", "0x030200", "0x10de");
        let p = detect_profile(&dir);
        assert_eq!(p, GpuProfile::NvidiaOptimus);
        assert_eq!(p.cmdline(), "i915.modeset=1 nvidia_drm.modeset=1 nvidia_drm.fbdev=1");
        assert_eq!(p.env_conf(), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_amd() {
        let dir = make_temp_dir("amd");
        add_pci_dev(&dir, "0000:03:00.0", "0x030000", "0x1002");
        let p = detect_profile(&dir);
        assert_eq!(p, GpuProfile::Amd);
        assert_eq!(p.cmdline(), "amdgpu.modeset=1");
        assert!(p.modprobe_conf().contains("blacklist nvidia"));
        assert_eq!(p.env_conf(), Some("AMD_VULKAN_ICD=RADV\n"));
        assert_eq!(p.immutable_stream(), "dank-os-amd");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_intel() {
        let dir = make_temp_dir("intel");
        add_pci_dev(&dir, "0000:00:02.0", "0x030000", "0x8086");
        let p = detect_profile(&dir);
        assert_eq!(p, GpuProfile::Intel);
        assert_eq!(p.cmdline(), "i915.modeset=1");
        assert!(p.modprobe_conf().contains("blacklist nvidia"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_vm_and_ignores_non_display_pci() {
        let dir = make_temp_dir("vm");
        add_pci_dev(&dir, "0000:00:01.0", "0x060000", "0x8086");
        add_pci_dev(&dir, "0000:00:02.0", "0x030000", "0x1af4");
        let p = detect_profile(&dir);
        assert_eq!(p, GpuProfile::Vm);
        assert_eq!(p.cmdline(), "");
        assert!(p.modprobe_conf().contains("blacklist nvidia"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_writes_expected_files_and_cleans_legacy() {
        let dir = make_temp_dir("apply");
        let root = dir.join("root");
        fs::create_dir_all(root.join("etc/modprobe.d")).unwrap();
        fs::write(root.join("etc/modprobe.d/dankos-nvidia.conf"), "old\n").unwrap();
        apply_profile(GpuProfile::Nvidia, &root, false).unwrap();
        assert!(!root.join("etc/modprobe.d/dankos-nvidia.conf").exists());
        assert_eq!(
            fs::read_to_string(root.join("etc/dankos/gpu-cmdline")).unwrap(),
            "nvidia_drm.modeset=1 nvidia_drm.fbdev=1\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("etc/dankos/gpu-profile")).unwrap(),
            "nvidia\n"
        );
        assert!(
            fs::read_to_string(root.join("etc/modprobe.d/dankos-gpu.conf"))
                .unwrap()
                .contains("blacklist nouveau")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    fn add_drm_card(sysfs: &Path, card: &str, vendor: &str) {
        let dev = sysfs.join("class/drm").join(card).join("device");
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("vendor"), format!("{}\n", vendor)).unwrap();
    }

    #[test]
    fn kwin_drm_single_nvidia_is_unset() {
        let dir = make_temp_dir("kwin-nvidia");
        add_drm_card(&dir, "card0", "0x10de");
        assert_eq!(kwin_drm_devices(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kwin_drm_single_amd_is_unset() {
        let dir = make_temp_dir("kwin-amd");
        add_drm_card(&dir, "card0", "0x1002");
        assert_eq!(kwin_drm_devices(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kwin_drm_single_intel_is_unset() {
        let dir = make_temp_dir("kwin-intel");
        add_drm_card(&dir, "card0", "0x8086");
        assert_eq!(kwin_drm_devices(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kwin_drm_vm_is_unset() {
        let dir = make_temp_dir("kwin-vm");
        add_drm_card(&dir, "card0", "0x1af4");
        fs::create_dir_all(dir.join("class/drm/card0-Virtual-1")).unwrap();
        assert_eq!(kwin_drm_devices(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kwin_drm_optimus_intel_first() {
        let dir = make_temp_dir("kwin-opt-intel0");
        add_drm_card(&dir, "card0", "0x8086");
        add_drm_card(&dir, "card1", "0x10de");
        fs::create_dir_all(dir.join("class/drm/card1-HDMI-A-1")).unwrap();
        assert_eq!(
            kwin_drm_devices(&dir).as_deref(),
            Some("KWIN_DRM_DEVICES=/dev/dri/card0:/dev/dri/card1")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kwin_drm_optimus_nvidia_numbered_first() {
        let dir = make_temp_dir("kwin-opt-nv0");
        add_drm_card(&dir, "card0", "0x10de");
        add_drm_card(&dir, "card1", "0x8086");
        assert_eq!(
            kwin_drm_devices(&dir).as_deref(),
            Some("KWIN_DRM_DEVICES=/dev/dri/card1:/dev/dri/card0")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kwin_drm_amd_hybrid_amd_first() {
        let dir = make_temp_dir("kwin-amd-hyb");
        add_drm_card(&dir, "card0", "0x10de");
        add_drm_card(&dir, "card1", "0x1002");
        assert_eq!(
            kwin_drm_devices(&dir).as_deref(),
            Some("KWIN_DRM_DEVICES=/dev/dri/card1:/dev/dri/card0")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn kwin_drm_missing_sysfs_is_unset() {
        let dir = make_temp_dir("kwin-missing");
        assert_eq!(kwin_drm_devices(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
