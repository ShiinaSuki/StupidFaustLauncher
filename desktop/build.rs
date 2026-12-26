//! Wrap the repository's original PNG in an ICO container without resampling.
#[cfg(windows)]
fn main() {
    use std::{env, fs, path::PathBuf};
    let asset = "web/app/assets/icon/icon.png";
    println!("cargo:rerun-if-changed={asset}");
    let data = fs::read(asset).expect("FaustLauncher icon");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = out.join("faust.ico");
    let rc = out.join("faust.rc");
    let w = u32::from_be_bytes(data[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(data[20..24].try_into().unwrap());
    assert!(w <= 256 && h <= 256);
    let mut raw = vec![0, 0, 1, 0, 1, 0, w as u8, h as u8, 0, 0, 1, 0, 32, 0];
    raw.extend_from_slice(&(data.len() as u32).to_le_bytes());
    raw.extend_from_slice(&22u32.to_le_bytes());
    raw.extend_from_slice(&data);
    fs::write(&icon, raw).unwrap();
    fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n",
            icon.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
#[cfg(not(windows))]
fn main() {}
