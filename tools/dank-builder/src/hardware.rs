use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HardwareProfile {
    pub name: String,
    pub reasoning: String,
    pub vision: String,
    pub reasoning_ctx: u32,
    pub vision_ctx: u32,
    pub thinking: bool,
}

pub fn detect_vram_mib() -> u32 {
    if let Ok(out) = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(first) = text.lines().next() {
                if let Ok(v) = first.trim().parse::<u32>() {
                    return v;
                }
            }
        }
    }
    0
}

pub fn detect_ram_mib() -> u32 {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: u32 = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            return kb / 1024;
        }
    }
    0
}

pub fn profile_for(vram_mib: u32, ram_mib: u32) -> HardwareProfile {
    if vram_mib >= 11 * 1024 {
        HardwareProfile {
            name: "large-gpu".into(),
            reasoning: "qwen3.5:9b".into(),
            vision: "qwen2.5vl:7b".into(),
            reasoning_ctx: 64000,
            vision_ctx: 8000,
            thinking: true,
        }
    } else if vram_mib >= 6 * 1024 {
        HardwareProfile {
            name: "laptop-gpu".into(),
            reasoning: "qwen3.5:4b".into(),
            vision: "qwen3-vl:4b-instruct".into(),
            reasoning_ctx: 64000,
            vision_ctx: 8000,
            thinking: false,
        }
    } else if ram_mib >= 12 * 1024 {
        HardwareProfile {
            name: "cpu".into(),
            reasoning: "qwen3.5:4b".into(),
            vision: "qwen3-vl:2b-instruct".into(),
            reasoning_ctx: 64000,
            vision_ctx: 4000,
            thinking: false,
        }
    } else {
        HardwareProfile {
            name: "cpu-small".into(),
            reasoning: "qwen3.5:2b".into(),
            vision: "qwen3-vl:2b-instruct".into(),
            reasoning_ctx: 64000,
            vision_ctx: 4000,
            thinking: false,
        }
    }
}

pub fn current_profile() -> HardwareProfile {
    profile_for(detect_vram_mib(), detect_ram_mib())
}

pub fn is_legacy_default(model: &str) -> bool {
    matches!(
        model,
        "qwen2.5:3b" | "qwen2.5vl:7b" | "qwen2.5vl:3b" | "qwen2.5vl"
    )
}
