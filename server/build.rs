use std::{env, fs, io, path::Path, path::PathBuf};

fn collect(root: &Path, dir: &Path, entries: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let mut paths = fs::read_dir(dir)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<Vec<_>>>()?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect(root, &path, entries)?;
        } else if path.extension().is_some_and(|ext| ext == "json") {
            let url = format!("/{}", path.strip_prefix(root).unwrap().display());
            entries.push((url, path));
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut entries = Vec::new();
    println!("cargo:rerun-if-changed=../results");
    collect(root, &root.join("results"), &mut entries)?;
    let mut source = String::from("const RESULTS: &[(&str, &str)] = &[\n");
    for (url, path) in entries {
        source.push_str(&format!("({url:?}, include_str!({path:?})),\n"));
    }
    source.push_str("];\n");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("results.rs"),
        source,
    )
}
