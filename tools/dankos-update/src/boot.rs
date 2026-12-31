use crate::sys::{read_to_string, rooted, write_string};

const STATE: &str = "/boot/dankos/boot-guard";

pub fn arm(next: &str, previous: &str) -> Result<(), String> {
    write_string(
        &rooted(STATE),
        &format!("pending=1\nboots=0\nnext={next}\nprevious={previous}\n"),
    )
    .map_err(|e| e.to_string())
}

pub fn mark_complete() -> Result<(), String> {
    let mut text = read_to_string(&rooted(STATE)).unwrap_or_default();
    if text.is_empty() {
        return Ok(());
    }
    text = text
        .lines()
        .map(|line| {
            if line.starts_with("pending=") {
                "pending=0".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    write_string(&rooted(STATE), &(text + "\n")).map_err(|e| e.to_string())
}

pub fn check_and_fallback() -> Result<Option<String>, String> {
    let Some(text) = read_to_string(&rooted(STATE)) else {
        return Ok(None);
    };
    let mut pending = false;
    let mut boots = 0u32;
    let mut previous = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("pending=") {
            pending = v == "1";
        } else if let Some(v) = line.strip_prefix("boots=") {
            boots = v.parse().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("previous=") {
            previous = v.to_string();
        }
    }
    if !pending {
        return Ok(None);
    }
    boots += 1;
    if boots >= 2 && !previous.is_empty() {
        write_string(
            &rooted(STATE),
            &format!("pending=0\nboots={boots}\nnext=\nprevious={previous}\nfallback=1\n"),
        )
        .map_err(|e| e.to_string())?;
        return Ok(Some(previous));
    }
    let next = text
        .lines()
        .find_map(|line| line.strip_prefix("next="))
        .unwrap_or("")
        .to_string();
    write_string(
        &rooted(STATE),
        &format!("pending=1\nboots={boots}\nnext={next}\nprevious={previous}\n"),
    )
    .map_err(|e| e.to_string())?;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
