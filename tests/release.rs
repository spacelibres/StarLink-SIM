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
fn research_docs_follow_source() {
    use starlink_sim::sband::{COUNT, FILES};
    use std::{fs, path::Path};
    let readme = include_str!("../README.md");
    assert!(readme.contains(&format!("**v{VERSION}**")));
    let theorems = include_str!("../formal/Downlink.lean")
        .lines()
        .filter(|s| s.starts_with("theorem ") || s.starts_with("lemma "))
        .count();
    for doc in [readme, include_str!("../docs/SCIENCE.md")] {
        assert!(doc.contains(&format!("{theorems} 条定理或引理")));
        assert!(doc.contains(&format!("{theorems} theorems or lemmas")));
    }
    let guide = include_str!("../docs/SBAND.md");
    let counts = guide.replace(',', "");
    for n in [FILES, COUNT] {
        assert!(counts.contains(&n.to_string()), "S-band count {n}");
    }
    let source = [
        include_str!("../src/main.rs"),
        include_str!("../src/atlas.rs"),
    ]
    .join("\n");
    for entry in fs::read_dir("docs").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|s| s != "md") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        let content = fs::read_to_string(&path).unwrap();
        let (zh, en) = content.split_once("## English").expect(name);
        assert!(
            zh.contains(['。', '，']) && en.split_whitespace().count() > 60,
            "{name}"
        );
        assert!(readme.contains(&format!("docs/{name}#english")), "{name}");
    }
    for doc in [readme, guide] {
        for line in doc.lines().filter(|s| s.starts_with("cargo run ")) {
            for flag in line
                .split_whitespace()
                .skip_while(|s| *s != "--")
                .skip(1)
                .filter(|s| s.starts_with("--"))
            {
                assert!(source.contains(&format!("\"{flag}\"")), "{flag}");
            }
        }
    }
    for link in readme
        .split("](")
        .skip(1)
        .map(|s| s.split(')').next().unwrap().split('#').next().unwrap())
    {
        if link.is_empty() || link.starts_with("https://") {
            continue;
        }
        assert!(Path::new(link).is_file(), "{link}");
        if link.ends_with(".png") {
            assert!(fs::read(link).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"))
        }
    }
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
