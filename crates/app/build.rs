//! Prepares the game for browsers, if the program is to have it.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");

    #[cfg(feature = "browser")]
    if let Err(problem) = browser::build() {
        println!("cargo::error=The game for browsers cannot be built: {problem}");
    }
}

#[cfg(feature = "browser")]
mod browser {
    use std::{env, error::Error, path::Path, process::Command};

    use wasm_bindgen_cli_support::Bindgen;

    const TARGET: &str = "wasm32-unknown-unknown";
    /// The views of the scenes are large, so the stack has 4 MiB.
    const FLAGS: &str = "-Ctarget-feature=+simd128 -Clink-arg=-zstack-size=4194304";

    /// Builds the player, and writes `player.js` and `player_bg.wasm` to the output directory.
    pub fn build() -> Result<(), Box<dyn Error>> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        println!("cargo::rerun-if-changed={}", root.join("crates").display());
        println!(
            "cargo::rerun-if-changed={}",
            root.join("Cargo.lock").display()
        );

        // The other build keeps its own directory locked.
        let place = root.join("target/browser");
        let mut cargo = Command::new(env::var("CARGO")?);
        cargo
            .args(["build", "--locked", "--release", "--package"])
            .args(["perihelion-web", "--target", TARGET])
            .arg("--target-dir")
            .arg(&place)
            .current_dir(&root);
        // Flags for the desktop do not concern browsers.
        for name in ["CARGO_ENCODED_RUSTFLAGS", "RUSTC_WORKSPACE_WRAPPER"] {
            cargo.env_remove(name);
        }
        cargo
            .env("RUSTFLAGS", FLAGS)
            .env("CARGO_PROFILE_RELEASE_LTO", "fat")
            .env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1");
        if !cargo.status()?.success() {
            return Err("see above".into());
        }

        let program = place.join(TARGET).join("release/perihelion_web.wasm");
        Bindgen::new()
            .input_path(program)
            .out_name("player")
            .web(true)?
            .typescript(false)
            .generate(env::var("OUT_DIR")?)?;
        Ok(())
    }
}
