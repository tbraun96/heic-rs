//! Which version of each package is measured, from the manifests that decide it.

/// The version under test: this checkout.
pub fn heic_rs_version() -> &'static str {
    include_str!("../../../Cargo.toml")
        .lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("Cargo.toml states the version")
}

/// The exact version this benchmark's Cargo.toml asks for.
pub fn pinned(package: &str) -> &'static str {
    include_str!("../Cargo.toml")
        .lines()
        .filter(|l| l.starts_with(&format!("{package} =")) || l.contains(&format!("\"{package}\"")))
        .find_map(|l| l.split_once("\"=")?.1.split('"').next())
        .expect("Cargo.toml pins the package")
}
