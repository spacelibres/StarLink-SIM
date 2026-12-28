use std::process::Command;
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn git(args: &[&str]) -> String {
    let r = Command::new("git").args(args).output().unwrap();
    assert!(r.status.success(), "git {args:?} failed");
    String::from_utf8(r.stdout).unwrap().trim().to_string()
}
#[test]
fn locked_release() {
    let log = include_str!("../CHANGELOG.md");
    let versions = log
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .collect::<Vec<_>>();
    assert_eq!(versions[0], VERSION);
    for pair in versions.windows(2) {
        let (prefix, patch) = pair[1].rsplit_once('.').unwrap();
        assert_eq!(
            pair[0],
            format!("{prefix}.{}", patch.parse::<u32>().unwrap() + 1)
        );
    }
    let lock = include_str!("../Cargo.lock").replace("\r", "");
    assert!(lock.contains(&format!("name = \"starlink-sim\"\nversion = \"{VERSION}\"")));
}
#[test]
#[ignore = "requires tagged Git history"]
fn annotated_release() {
    assert_eq!(git(&["status", "--porcelain"]), "");
    let mut head = git(&["rev-parse", "HEAD"]);
    for version in include_str!("../CHANGELOG.md")
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
    {
        let tag = format!("v{version}");
        assert_eq!(git(&["cat-file", "-t", &tag]), "tag");
        assert_eq!(git(&["rev-parse", &format!("{tag}^{{commit}}")]), head);
        let toml = git(&["show", &format!("{tag}:Cargo.toml")]);
        assert!(
            toml.lines()
                .any(|line| line == format!("version = \"{version}\""))
        );
        head = git(&["show", "-s", "--format=%P", &format!("{tag}^{{}}")]);
    }
}
