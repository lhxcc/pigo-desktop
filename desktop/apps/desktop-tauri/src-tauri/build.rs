use std::env;
use std::io;
use std::path::{Path, PathBuf};

fn main() {
    build();
    embed_windows_resources();
}

/// Runs Tauri's build script without its app manifest.
///
/// Tauri embeds the manifest through the Windows resource compiler, which is
/// missing on this machine (no `rc.exe`/`mt.exe`; the repo already carries a
/// `.msvc` linker workaround for that). Skipping its resources keeps the two
/// paths from fighting over RT_MANIFEST; [`embed_windows_resources`] supplies
/// the manifest, icon and version info instead.
#[cfg(windows)]
fn build() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest()),
    )
    .expect("tauri-build failed");
}

#[cfg(not(windows))]
fn build() {
    tauri_build::build();
}

/// Embeds the Windows resources the linker can carry without a resource
/// compiler: RT_MANIFEST (the Common-Controls v6 dependency), the application
/// icon and VERSIONINFO.
///
/// The manifest is what keeps the binary loadable: without it the process never
/// activates the v6 assembly, `comctl32!TaskDialogIndirect` (imported by rfd
/// through the dialog plugin) cannot be resolved, and the binary dies at load
/// with 0xC0000139 STATUS_ENTRYPOINT_NOT_FOUND before `main` runs. Shipping the
/// `.res` straight to `link.exe` needs neither `rc.exe` nor `mt.exe`, so debug
/// and release builds are identical.
#[cfg(windows)]
fn embed_windows_resources() {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");
    let res_path = Path::new(&out_dir).join("app-resources.res");

    let mut resources = ResFile::new();
    resources.add(RT_MANIFEST, 1, include_str!("app.manifest").as_bytes());
    add_icons(&mut resources);
    resources.add(RT_VERSIONINFO, 1, &version_info());

    std::fs::write(&res_path, resources.into_bytes()).expect("write app-resources.res");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}

#[cfg(not(windows))]
fn embed_windows_resources() {}

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSIONINFO: u16 = 16;
const RT_MANIFEST: u16 = 24;
/// `tauri_utils::platform::WINDOWS_APP_ICON_RESOURCE_ID`: Tauri reads the
/// window icon back from RT_GROUP_ICON under this id, where a resource
/// compiler would have put it.
const APP_ICON_ID: u16 = 32512;
/// 0x0409 (en-US), the language every resource entry is tagged with.
const LANG_EN_US: u16 = 0x0409;

/// Adds every image of the application `.ico` as RT_ICON plus the matching
/// RT_GROUP_ICON, which is what Explorer and the window icon pick up.
fn add_icons(resources: &mut ResFile) {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    // `tauri.conf.json` lists `bundle.icon` relative to `src-tauri`, so the
    // bundled icon lives one level up; `icons/` is Tauri's own default.
    let candidates = [
        root.join("..").join("build").join("icon.ico"),
        root.join("icons").join("icon.ico"),
    ];
    let Some(path) = candidates.iter().find(|candidate| candidate.exists()) else {
        println!("cargo:warning=no application .ico found; building without an icon");
        return;
    };
    let images = match read_ico(path) {
        Ok(images) if !images.is_empty() => images,
        Ok(_) => {
            println!(
                "cargo:warning={} has no images; building without an icon",
                path.display()
            );
            return;
        }
        Err(error) => {
            println!(
                "cargo:warning=cannot read {}: {error}; building without an icon",
                path.display()
            );
            return;
        }
    };
    println!("cargo:rerun-if-changed={}", path.display());

    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes()); // reserved
    group.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    group.extend_from_slice(&(images.len() as u16).to_le_bytes());

    for (index, image) in images.iter().enumerate() {
        let id = index as u16 + 1;
        resources.add(RT_ICON, id, &image.data);
        group.extend_from_slice(&[image.width, image.height, image.color_count, 0]);
        group.extend_from_slice(&image.planes.to_le_bytes());
        group.extend_from_slice(&image.bit_count.to_le_bytes());
        group.extend_from_slice(&(image.data.len() as u32).to_le_bytes());
        group.extend_from_slice(&id.to_le_bytes());
    }
    resources.add(RT_GROUP_ICON, APP_ICON_ID, &group);
}

struct IconImage {
    width: u8,
    height: u8,
    color_count: u8,
    planes: u16,
    bit_count: u16,
    data: Vec<u8>,
}

/// Parses an `.ico` container into its raw images. The payload is copied as-is:
/// Windows accepts both DIB and PNG frames inside an icon group.
fn read_ico(path: &Path) -> io::Result<Vec<IconImage>> {
    let bytes = std::fs::read(path)?;
    if bytes.len() < 6 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "icon header too short"));
    }
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let mut images = Vec::with_capacity(count);
    for index in 0..count {
        let entry = 6 + index * 16;
        if entry + 16 > bytes.len() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "truncated icon entry"));
        }
        let width = bytes[entry];
        let height = bytes[entry + 1];
        let color_count = bytes[entry + 2];
        let planes = u16::from_le_bytes([bytes[entry + 4], bytes[entry + 5]]);
        let bit_count = u16::from_le_bytes([bytes[entry + 6], bytes[entry + 7]]);
        let size = u32::from_le_bytes([
            bytes[entry + 8],
            bytes[entry + 9],
            bytes[entry + 10],
            bytes[entry + 11],
        ]) as usize;
        let offset = u32::from_le_bytes([
            bytes[entry + 12],
            bytes[entry + 13],
            bytes[entry + 14],
            bytes[entry + 15],
        ]) as usize;
        if offset + size > bytes.len() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "truncated icon image"));
        }
        images.push(IconImage {
            width,
            height,
            color_count,
            planes,
            bit_count,
            data: bytes[offset..offset + size].to_vec(),
        });
    }
    Ok(images)
}

/// Builds the VS_VERSIONINFO block from the crate metadata.
fn version_info() -> Vec<u8> {
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let name = env::var("CARGO_PKG_NAME").unwrap_or_else(|_| "pigo-desktop".into());
    let mut numbers = [0u16; 4];
    for (slot, part) in numbers.iter_mut().zip(version.split(['.', '-', '+'])) {
        *slot = part.parse().unwrap_or(0);
    }
    let file_ms = (u32::from(numbers[0]) << 16) | u32::from(numbers[1]);
    let file_ls = (u32::from(numbers[2]) << 16) | u32::from(numbers[3]);

    let mut fixed = Vec::with_capacity(52);
    fixed.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes()); // VS_FFI_SIGNATURE
    fixed.extend_from_slice(&0x0001_0000u32.to_le_bytes()); // VS_FFI_STRUCVERSION
    fixed.extend_from_slice(&file_ms.to_le_bytes());
    fixed.extend_from_slice(&file_ls.to_le_bytes());
    fixed.extend_from_slice(&file_ms.to_le_bytes()); // product version
    fixed.extend_from_slice(&file_ls.to_le_bytes());
    fixed.extend_from_slice(&0x3Fu32.to_le_bytes()); // VS_FFI_FILEFLAGSMASK
    fixed.extend_from_slice(&0u32.to_le_bytes()); // flags
    fixed.extend_from_slice(&0x0004_0004u32.to_le_bytes()); // VOS_NT_WINDOWS32
    fixed.extend_from_slice(&1u32.to_le_bytes()); // VFT_APP
    fixed.extend_from_slice(&0u32.to_le_bytes()); // subtype
    fixed.extend_from_slice(&0u32.to_le_bytes());
    fixed.extend_from_slice(&0u32.to_le_bytes());

    let mut strings = Vec::new();
    for (key, value) in [
        ("FileDescription", name.as_str()),
        ("FileVersion", version.as_str()),
        ("InternalName", name.as_str()),
        ("OriginalFilename", "pigo-desktop.exe"),
        ("ProductName", name.as_str()),
        ("ProductVersion", version.as_str()),
    ] {
        push_block(&mut strings, string_block(key, value));
    }
    let table = block(0, 1, "040904B0", &[], &strings);
    let string_file_info = block(0, 1, "StringFileInfo", &[], &table);

    // Translation: 0x0409 en-US with code page 1200 (Unicode).
    let translation = block(4, 0, "Translation", &0x04B0_0409u32.to_le_bytes(), &[]);
    let var_file_info = block(0, 1, "VarFileInfo", &[], &translation);

    let mut children = Vec::new();
    push_block(&mut children, string_file_info);
    push_block(&mut children, var_file_info);

    block(52, 0, "VS_VERSION_INFO", &fixed, &children)
}

/// One VS_VERSIONINFO node: header, key, value, children, all DWORD aligned.
fn block(value_len: u16, type_id: u16, key: &str, value: &[u8], children: &[u8]) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&0u16.to_le_bytes()); // wLength, patched below
    buf.extend_from_slice(&value_len.to_le_bytes());
    buf.extend_from_slice(&type_id.to_le_bytes());
    for unit in key.encode_utf16() {
        buf.extend_from_slice(&unit.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes()); // NUL terminator
    pad4(&mut buf);
    buf.extend_from_slice(value);
    if !value.is_empty() {
        pad4(&mut buf);
    }
    buf.extend_from_slice(children);
    let length = buf.len() as u16;
    buf[0..2].copy_from_slice(&length.to_le_bytes());
    buf
}

fn string_block(key: &str, value: &str) -> Vec<u8> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let mut raw = Vec::with_capacity((units.len() + 1) * 2);
    for unit in &units {
        raw.extend_from_slice(&unit.to_le_bytes());
    }
    raw.extend_from_slice(&0u16.to_le_bytes());
    // For text values wValueLength counts UTF-16 units including the NUL.
    block((units.len() + 1) as u16, 1, key, &raw, &[])
}

fn push_block(target: &mut Vec<u8>, node: Vec<u8>) {
    target.extend_from_slice(&node);
    pad4(target);
}

fn pad4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

/// Minimal Windows `.res` writer: a root record followed by one 32-byte header
/// per resource.
struct ResFile {
    bytes: Vec<u8>,
}

impl ResFile {
    fn new() -> Self {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0u32.to_le_bytes()); // root data size
        bytes.extend_from_slice(&32u32.to_le_bytes()); // root header size
        bytes.extend_from_slice(&[0u8; 24]);
        Self { bytes }
    }

    fn add(&mut self, type_id: u16, name_id: u16, data: &[u8]) {
        self.bytes
            .extend_from_slice(&(data.len() as u32).to_le_bytes());
        self.bytes.extend_from_slice(&32u32.to_le_bytes());
        self.bytes.extend_from_slice(&0xFFFFu16.to_le_bytes()); // type is an ordinal
        self.bytes.extend_from_slice(&type_id.to_le_bytes());
        self.bytes.extend_from_slice(&0xFFFFu16.to_le_bytes()); // name is an ordinal
        self.bytes.extend_from_slice(&name_id.to_le_bytes());
        self.bytes.extend_from_slice(&0u32.to_le_bytes()); // data version
        self.bytes.extend_from_slice(&0u16.to_le_bytes()); // memory flags
        self.bytes.extend_from_slice(&LANG_EN_US.to_le_bytes());
        self.bytes.extend_from_slice(&0u32.to_le_bytes()); // version
        self.bytes.extend_from_slice(&0u32.to_le_bytes()); // characteristics
        self.bytes.extend_from_slice(data);
        while self.bytes.len() % 4 != 0 {
            self.bytes.push(0);
        }
    }

    fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}