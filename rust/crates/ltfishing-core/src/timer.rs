pub fn format_online_time(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds / 60) % 60;
    let secs = seconds % 60;
    if hours < 10 {
        format!("{hours:02}:{minutes:02}:{secs:02}")
    } else {
        format!("{hours}:{minutes:02}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_online_time() {
        assert_eq!(format_online_time(0), "00:00:00");
        assert_eq!(format_online_time(59), "00:00:59");
        assert_eq!(format_online_time(3661), "01:01:01");
        assert_eq!(format_online_time(36000), "10:00:00");
        assert_eq!(format_online_time(360000), "100:00:00");
    }
}
