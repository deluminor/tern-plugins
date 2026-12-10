use std::time::{SystemTime, UNIX_EPOCH};

pub fn local_hh_mm(at: SystemTime) -> String {
    let seconds = at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs()) as libc::time_t;
    let mut parts: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid for the call; localtime_r is the thread-safe variant.
    let converted = unsafe { libc::localtime_r(&seconds, &mut parts) };
    if converted.is_null() {
        return format!("{:02}:{:02}", (seconds / 3600) % 24, (seconds / 60) % 60);
    }
    format!("{:02}:{:02}", parts.tm_hour, parts.tm_min)
}

pub fn now() -> String {
    local_hh_mm(SystemTime::now())
}
