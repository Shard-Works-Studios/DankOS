pub fn step(id: &str, label: &str) {
    println!("PROGRESS {id} {label}");
}

pub fn fail(code: &str, message: &str) {
    eprintln!("ERROR {code} {message}");
}

pub fn parse_progress(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("PROGRESS ")?;
    let (id, label) = rest.split_once(' ')?;
    if id.is_empty() || label.is_empty() {
        return None;
    }
    Some((id.to_string(), label.to_string()))
}

pub fn parse_error(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("ERROR ")?;
    let (code, message) = rest.split_once(' ')?;
    if code.is_empty() || message.is_empty() {
        return None;
    }
    Some((code.to_string(), message.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_and_error_lines() {
        assert_eq!(
            parse_progress("PROGRESS snapshot Saving a restore point"),
            Some(("snapshot".into(), "Saving a restore point".into()))
        );
        assert_eq!(
            parse_error("ERROR DANKOS-UPD-PACMAN Package update failed"),
            Some(("DANKOS-UPD-PACMAN".into(), "Package update failed".into()))
        );
        assert!(parse_progress("Updating Arch packages").is_none());
    }
}
