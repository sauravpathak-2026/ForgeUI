use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/forge.rc");
    println!("cargo:rerun-if-changed=assets/forge.ico");
    let target = env::var("TARGET").unwrap();
    if cfg!(windows) && target == "x86_64-pc-windows-gnu" {
        // Rust's Windows GNU linker bundle doesn't include GCC's C preprocessor.
        // This one-line resource needs no macros. Pass it straight to windres
        // using the Windows text filter, independent of the project path.
        println!("cargo:rerun-if-env-changed=WINDRES");
        let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("forge-icon.o");
        let status = Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()))
            .current_dir("assets")
            .args([
                "--preprocessor=more.com",
                "--target=pe-x86-64",
                "--output-format=coff",
                "--input",
                "forge.rc",
                "--output",
            ])
            .arg(&object)
            .status()
            .expect("Install MinGW binutils and put windres.exe on PATH");
        assert!(status.success(), "Could not build the FORGE icon");
        println!("cargo:rustc-link-arg-bins={}", object.display());
    } else if target.contains("windows") {
        embed_resource::compile("assets/forge.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("Could not compile Windows icon resources");
    }
}
