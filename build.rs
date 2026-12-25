use std::{env, fs, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = std::path::PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut rgba = vec![];
    let mut ico = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
    for n in [
        40 + 256 * 256 * 4 + 8192u32,
        22,
        40,
        256,
        512,
        0x200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ] {
        ico.extend(n.to_le_bytes());
    }
    for y in 0..256i32 {
        for x in 0..256i32 {
            let a = (x - 128).abs();
            let b = (y - 128).abs();
            let inside = (a - 69).max(0).pow(2) + (b - 69).max(0).pow(2) <= 56 * 56;
            let white = (a <= 13 && (54..145).contains(&y))
                || (a <= 61 && (136..170).contains(&(y + a)))
                || (a <= 62 && (185..205).contains(&y));
            rgba.extend(if !inside {
                [0, 0, 0, 0]
            } else if white {
                [255; 4]
            } else {
                [(155 - y / 4) as u8, (92 - x / 6) as u8, 245, 255]
            });
        }
    }
    fs::write(dir.join("icon.rgba"), &rgba).unwrap();
    for row in rgba.chunks(1024).rev() {
        for p in row.chunks(4) {
            ico.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    ico.resize(ico.len() + 8192, 0);
    fs::write(dir.join("vido.ico"), ico).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    fs::write(dir.join("app.rc"), "1 ICON \"vido.ico\"\n").unwrap();
    assert!(Command::new("windres")
        .current_dir(&dir)
        .args(["app.rc", "-O", "coff", "-o", "app.o"])
        .status()
        .unwrap()
        .success());
    println!(
        "cargo:rustc-link-arg-bin=vido={}",
        dir.join("app.o").display()
    );
}
