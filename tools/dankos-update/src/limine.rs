use crate::sys::{read_to_string, rooted, write_string};
use std::path::PathBuf;

pub fn pin_root_subvol(subvol: &str) -> Result<(), String> {
    let conf = limine_conf();
    let Some(text) = read_to_string(&conf) else {
        if crate::sys::prefix().is_some() {
            write_string(&conf, &format!("cmdline: rootflags=subvol={subvol} rw\n"))
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        return Err(format!("missing {}", conf.display()));
    };
    let mut out = String::new();
    for line in text.lines() {
        if line.contains("rootflags=subvol=") {
            out.push_str(&replace_subvol(line, subvol));
        } else if line.trim_start().starts_with("cmdline:") && !line.contains("rootflags=") {
            out.push_str(line);
            out.push_str(&format!(" rootflags=subvol={subvol}"));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    write_string(&conf, &out).map_err(|e| e.to_string())
}

pub fn snapshot_subvol(snapshot: &str) -> String {
    if snapshot.starts_with('/') {
        snapshot.trim_start_matches('/').to_string()
    } else {
        format!("@/.snapshots/{snapshot}/snapshot")
    }
}

fn replace_subvol(line: &str, subvol: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(idx) = rest.find("rootflags=subvol=") {
        out.push_str(&rest[..idx]);
        out.push_str("rootflags=subvol=");
        out.push_str(subvol);
        rest = &rest[idx + "rootflags=subvol=".len()..];
        let end = rest
            .find(|c: char| c.is_whitespace() || c == ',')
            .unwrap_or(rest.len());
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn limine_conf() -> PathBuf {
    let boot = rooted("/boot/limine.conf");
    if boot.exists() || crate::sys::prefix().is_some() {
        boot
    } else {
        rooted("/boot/limine/limine.conf")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_subvol_rewrites_pinned_root() {
        let line = "    cmdline: root=UUID=abc rootflags=subvol=/@ rw";
        assert_eq!(
            replace_subvol(line, "@/.snapshots/42/snapshot"),
            "    cmdline: root=UUID=abc rootflags=subvol=@/.snapshots/42/snapshot rw"
        );
    }
}
