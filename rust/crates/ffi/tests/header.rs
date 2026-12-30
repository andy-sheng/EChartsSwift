//! The three lists of the C functions: the Rust code, `include/echarts.h`, and the stub for the linker of the Swift
//! package, which `scripts/build-rust-core.sh` writes.

use std::collections::BTreeSet;
use std::path::Path;

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The names in front of which `before` stands
fn names<'a>(text: &'a str, before: &str) -> BTreeSet<&'a str> {
    let rest = |(at, _): (usize, &str)| &text[at + before.len()..];
    let name = |rest: &'a str| &rest[..rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len())];
    text.match_indices(before).map(rest).map(name).filter(|name| name.starts_with("ech_")).collect()
}

#[test]
fn the_header_and_the_linker_stub_name_every_function() {
    let code = ["src/lib.rs", "src/api.rs", "src/chart.rs", "src/platform.rs"].map(read).concat();
    let exported = names(&code, "extern \"C\" fn ");
    assert!(exported.len() > 30, "{exported:?}");

    let header = read("include/echarts.h");
    // A declaration starts its line.
    let declared: BTreeSet<&str> = header
        .lines()
        .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()) && !line.starts_with("typedef"))
        .filter_map(|line| line.split('(').next()?.rsplit([' ', '*']).next())
        .filter(|name| name.starts_with("ech_"))
        .collect();
    assert_eq!(exported, declared, "src and include/echarts.h");

    let stub = read("../../../Sources/CECharts/libecharts_ffi.tbd");
    assert_eq!(exported, names(&stub, "- _"), "run scripts/build-rust-core.sh");
}
