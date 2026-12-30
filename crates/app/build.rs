//! Gives the program its icon on Windows, and prepares the game for browsers if the program is to have it.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");

    println!("cargo::rerun-if-changed=icon/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows")
        && let Err(problem) = describe_program()
    {
        println!("cargo::error=The program cannot get its icon: {problem}");
    }

    #[cfg(feature = "browser")]
    if let Err(problem) = browser::build() {
        println!("cargo::error=The game for browsers cannot be built: {problem}");
    }
}

/// Puts the icon into the program, and the name that Windows shows for it.
fn describe_program() -> std::io::Result<()> {
    winresource::WindowsResource::new()
        .set_icon("icon/icon.ico")
        .set("ProductName", "Perihelion")
        .set("FileDescription", "Perihelion")
        .compile()
}

#[cfg(feature = "browser")]
mod browser {
    use std::{env, error::Error, fs, path::Path, process::Command};

    use wasm_bindgen_cli_support::Bindgen;

    const TARGET: &str = "wasm32-unknown-unknown";
    /// How it is compiled, which `Cargo.toml` describes.
    const PROFILE: &str = "browser";
    /// The views of the scenes are large, so the stack has 4 MiB.
    const FLAGS: &str = "-Ctarget-feature=+simd128 -Clink-arg=-zstack-size=4194304";

    /// How hard `zstd` tries. More than this hardly helps.
    const LEVEL: i32 = 19;

    /// Builds the player, and writes `player.js` and `player.wasm.zst` to the output directory.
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
            .args(["build", "--locked", "--profile", PROFILE, "--package"])
            .args(["perihelion-web", "--target", TARGET])
            .arg("--target-dir")
            .arg(&place)
            .current_dir(&root);
        // Flags for the desktop do not concern browsers.
        for name in ["CARGO_ENCODED_RUSTFLAGS", "RUSTC_WORKSPACE_WRAPPER"] {
            cargo.env_remove(name);
        }
        cargo.env("RUSTFLAGS", FLAGS);
        if !cargo.status()?.success() {
            return Err("see above".into());
        }

        let program = place.join(TARGET).join(PROFILE).join("perihelion_web.wasm");
        let output = env::var("OUT_DIR")?;
        let output = Path::new(&output);
        Bindgen::new()
            .input_path(program)
            .out_name("player")
            .web(true)?
            .typescript(false)
            .remove_name_section(true)
            .generate(output)?;

        let program = fs::read(output.join("player_bg.wasm"))?;
        let packed = zstd::bulk::compress(&program, LEVEL)?;
        fs::write(output.join("player.wasm.zst"), packed)?;
        Ok(())
    }
}
