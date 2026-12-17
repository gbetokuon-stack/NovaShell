//! Quick power plan switcher (`reshell saver on|off`).

use std::process::Command;

const GUID_POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

pub fn target_guid(on: bool) -> &'static str {
    if on { GUID_POWER_SAVER } else { GUID_BALANCED }
}

pub fn run(on: bool) -> i32 {
    let guid = target_guid(on);
    match Command::new("powercfg").args(["/setactive", guid]).status() {
        Ok(st) if st.success() => 0,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_expected_plan_guids() {
        assert_eq!(target_guid(true), GUID_POWER_SAVER);
        assert_eq!(target_guid(false), GUID_BALANCED);
    }
}
