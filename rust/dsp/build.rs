//! Generate the native descriptor table from the same data used by the browser preview.
use std::{env, fs, path::PathBuf};
fn main() {
    let source = "src/granular/parameters.tsv";
    println!("cargo:rerun-if-changed={source}");
    let schema = fs::read_to_string(source).expect("granular parameter schema");
    let mut table = String::from("[\n");
    for line in schema.lines().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 7);
        let [id, name, unit, min, max, initial, skew] = fields[..] else {
            unreachable!()
        };
        table.push_str(&format!(
            "p!({id:?},{name:?},{unit:?},{min},{max},{initial},{skew}),\n"
        ));
    }
    table.push(']');
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("parameters.rs"),
        table,
    )
    .unwrap();
}
