//! Default component selection, dependency linking, and install/uninstall ordering.

pub const RUST_EXPLORER: &str = "rust-explorer";

pub fn selected_by_default(name: &str, installed: bool) -> bool {
    name != RUST_EXPLORER || installed
}

pub fn install_order<'a, I: Iterator<Item = usize>>(
    names: &[&'a str],
    defaults: impl Fn() -> I,
    find: impl Fn(&str) -> Option<usize>,
) -> Result<Vec<usize>, &'a str> {
    let mut indices = Vec::new();
    for &name in names {
        if name == "all" {
            indices.extend(defaults());
        } else {
            indices.push(find(name).ok_or(name)?);
        }
    }
    indices.sort_unstable();
    indices.dedup();
    Ok(indices)
}

pub fn express_pick(name: &str, bulk: bool, installed: bool) -> bool {
    installed || (bulk && selected_by_default(name, false))
}

pub fn plan(
    rows: &[usize],
    installed: impl Fn(usize) -> bool,
    wanted: impl Fn(usize) -> bool,
) -> (Vec<usize>, Vec<usize>) {
    let remove = rows
        .iter()
        .rev()
        .copied()
        .filter(|&i| installed(i) && !wanted(i))
        .collect();
    let install = rows
        .iter()
        .copied()
        .filter(|&i| !installed(i) && wanted(i))
        .collect();
    (remove, install)
}

pub fn linked(name: &str, on: bool) -> Option<(&'static str, bool)> {
    match (name, on) {
        (RUST_EXPLORER, true) => Some(("topbar", true)),
        ("topbar", false) => Some((RUST_EXPLORER, false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_order_expands_defaults_and_deduplicates() {
        let plugins = ["rust-search", "topbar", RUST_EXPLORER, "rs-du"];
        let defaults = || [0, 1, 3].into_iter();
        let find = |n: &str| plugins.iter().position(|&p| p == n);
        assert_eq!(
            install_order(&[RUST_EXPLORER, "all", "topbar"], defaults, find),
            Ok(vec![0, 1, 2, 3])
        );
        assert_eq!(install_order(&["unknown"], defaults, find), Err("unknown"));
    }

    #[test]
    fn plan_removes_backwards_and_installs_forwards() {
        let inst = [true, true, false, false, true];
        let want = [true, false, true, false, false];
        let (rm, add) = plan(&[0, 1, 2, 3, 4], |i| inst[i], |i| want[i]);
        assert_eq!(rm, vec![4, 1]);
        assert_eq!(add, vec![2]);
    }

    #[test]
    fn explorer_and_topbar_link() {
        assert_eq!(linked(RUST_EXPLORER, true), Some(("topbar", true)));
        assert_eq!(linked("topbar", false), Some((RUST_EXPLORER, false)));
        assert_eq!(linked("topbar", true), None);
    }

    #[test]
    fn express_leaves_unrequested_explorer_off() {
        assert!(express_pick("topbar", true, false));
        assert!(!express_pick(RUST_EXPLORER, true, false));
        assert!(express_pick(RUST_EXPLORER, true, true));
    }
}
