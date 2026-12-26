// Builds the .ico next to build.bat into the exe (Explorer, window, tray). Without one, the default icon stays.
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // a file that never exists: this then runs on every build, so a new or swapped icon is noticed
    println!("cargo:rerun-if-changed=always");

    let mut logo = root.join("assets/msi_logo.svg");
    if !logo.exists() {
        println!("cargo:warning=assets/msi_logo.svg is missing, using a plain shield as the lid logo");
        logo = out.join("logo.svg");
        fs::write(&logo, r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="12"><path d="M1 1H9V7L5 11L1 7Z"/></svg>"#).unwrap();
    }
    println!("cargo:rustc-env=MSI_LOGO={}", logo.display());

    let mut icons: Vec<PathBuf> = fs::read_dir(&root).unwrap().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico"))).collect();
    icons.sort_by_key(|p| (!p.ends_with("msi_rgb_tool.ico"), p.to_string_lossy().to_lowercase()));
    let mut code = String::from("const WINDOW_ICON: Option<&[u8]> = None;");
    if let Some(path) = icons.first() {
        let (res, largest) = resource(&fs::read(path).unwrap()).unwrap_or_else(|| panic!("{} is not a valid .ico file", path.display()));
        fs::write(out.join("icon.bin"), largest).unwrap();
        code = "const WINDOW_ICON: Option<&[u8]> = Some(include_bytes!(\"icon.bin\"));".into();
        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            fs::write(out.join("icon.res"), res).unwrap();
            println!("cargo:rustc-link-arg-bins={}", out.join("icon.res").display());
        }
    }
    fs::write(out.join("icon.rs"), code).unwrap();
}

/// An .ico as a Windows resource file (icons 1.. and the group 1), plus its largest image.
fn resource(ico: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(ico.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(ico.get(at..at + 4)?.try_into().ok()?));
    let count = u16_at(4)?;
    if u16_at(0)? != 0 || u16_at(2)? != 1 || count == 0 { return None; }

    fn add(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
        for v in [data.len() as u32, 32, 0xFFFF | (kind as u32) << 16, 0xFFFF | (id as u32) << 16, 0] { res.extend(v.to_le_bytes()); }
        for v in [0x1030u16, 0x0409] { res.extend(v.to_le_bytes()); }
        res.extend([0; 8]);
        res.extend(data);
        while res.len() % 4 != 0 { res.push(0); }
    }
    // a resource file starts with an empty entry
    let mut res = Vec::new();
    for v in [0u32, 32, 0xFFFF, 0xFFFF, 0, 0, 0, 0] { res.extend(v.to_le_bytes()); }
    let mut group: Vec<u8> = [0u16, 1, count].iter().flat_map(|v| v.to_le_bytes()).collect();
    let (mut largest, mut best) = (Vec::new(), 0);
    for i in 0..count {
        let e = 6 + i as usize * 16;
        let (size, offset) = (u32_at(e + 8)? as usize, u32_at(e + 12)? as usize);
        let image = ico.get(offset..offset.checked_add(size)?)?;
        add(&mut res, 3, i + 1, image);
        group.extend(ico.get(e..e + 4)?);
        for v in [u16_at(e + 4)?.max(1), match u16_at(e + 6)? { 0 => 32, bits => bits }] { group.extend(v.to_le_bytes()); }
        group.extend((size as u32).to_le_bytes());
        group.extend((i + 1).to_le_bytes());
        let width = match ico[e] { 0 => 256, w => w as u32 };
        if width > best { (largest, best) = (image.to_vec(), width); }
    }
    add(&mut res, 14, 1, &group);
    Some((res, largest))
}
