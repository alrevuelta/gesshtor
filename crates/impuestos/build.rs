//! Antes de compilar: el commit del que sale el ejecutable, para saber siempre de qué código es
//! (`gesshtor --version`, y lo que se guarda en `fuentes/` y en los informes de fallos: `VERSION`). El de `$GESSHTOR_COMMIT` si viene de fuera; si no, el de git, con «-sucio» si hay
//! cambios sin commit.
use std::path::PathBuf;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn main() {
    let commit = std::env::var("GESSHTOR_COMMIT").ok().filter(|c| !c.trim().is_empty()).unwrap_or_else(|| match git(&["rev-parse", "--short=12", "HEAD"]) {
        Some(c) if git(&["status", "--porcelain"]).is_some_and(|s| !s.is_empty()) => format!("{c}-sucio"),
        Some(c) => c,
        None => "sin-commit".into(),
    });
    println!("cargo::rustc-env=GESSHTOR_COMMIT={commit}");
    println!("cargo::rerun-if-env-changed=GESSHTOR_COMMIT");
    // La versión: la de la release para la que se compila (`$GESSHTOR_VERSION`, de su etiqueta: «v0.1.1» → «0.1.1»);
    // si no, la de Cargo.toml.
    let version = std::env::var("GESSHTOR_VERSION").ok().map(|v| v.trim().trim_start_matches('v').to_string()).filter(|v| !v.is_empty());
    let version = version.unwrap_or_else(|| std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    println!("cargo::rustc-env=GESSHTOR_VERSION={version}");
    println!("cargo::rerun-if-env-changed=GESSHTOR_VERSION");
    // Se vuelve a mirar si cambia el código de cualquier crate de gesshtor o git (otro commit, algo añadido); solo lo
    // que existe, para no recompilar siempre. Las rutas de git, como las da git (en un worktree, .git es un fichero).
    let mut mirar = vec![PathBuf::from("build.rs")];
    if let Some(raiz) = git(&["rev-parse", "--show-toplevel"]).map(PathBuf::from) {
        mirar.extend(["Cargo.toml", "Cargo.lock", "src", "crates"].map(|p| raiz.join(p)));
    }
    mirar.extend(["HEAD", "index", "refs", "packed-refs"].iter().filter_map(|p| git(&["rev-parse", "--git-path", p]).map(PathBuf::from)));
    for p in mirar.iter().filter(|p| p.exists()) {
        println!("cargo::rerun-if-changed={}", p.display());
    }
}
