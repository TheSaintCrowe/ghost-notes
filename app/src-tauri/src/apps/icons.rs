use crate::win32::to_wide;
use base64::Engine;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn icon(exe: &str) -> Option<String> {
    if exe.is_empty() {
        return None;
    }
    program_icon(exe).or_else(|| store_icon(Path::new(exe)).map(|png| to_data_url(&png)))
}

fn program_icon(exe: &str) -> Option<String> {
    const SIZE: i32 = 48;
    if !Path::new(exe).is_file() {
        return None;
    }
    let mut pixels = unsafe {
        let mut handle: HICON = std::ptr::null_mut();
        if SHDefExtractIconW(to_wide(exe).as_ptr(), 0, 0, &mut handle, std::ptr::null_mut(), SIZE as u32) != 0
            || handle.is_null()
        {
            return None;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = SIZE;
        info.bmiHeader.biHeight = -SIZE;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let mut out = Vec::new();
        if !bitmap.is_null() {
            let old = SelectObject(dc, bitmap as _);
            DrawIconEx(dc, 0, 0, handle, SIZE, SIZE, 0, std::ptr::null_mut(), DI_NORMAL);
            GdiFlush();
            out = std::slice::from_raw_parts(bits as *const u8, (SIZE * SIZE * 4) as usize).to_vec();
            SelectObject(dc, old);
            DeleteObject(bitmap as _);
        }
        DeleteDC(dc);
        DestroyIcon(handle);
        out
    };
    let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        if opaque && (p[0], p[1], p[2]) != (0, 0, 0) {
            p[3] = 255;
        }
    }
    let img = image::RgbaImage::from_raw(SIZE as u32, SIZE as u32, pixels)?;
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(to_data_url(&png.into_inner()))
}

fn store_icon(exe: &Path) -> Option<Vec<u8>> {
    let home = exe.ancestors().skip(1).take(6).find(|f| f.join("AppxManifest.xml").is_file())?;
    let manifest = std::fs::read_to_string(home.join("AppxManifest.xml")).ok()?;
    let logo = home.join(manifest.split("Square44x44Logo=\"").nth(1)?.split('"').next()?);
    let stem = logo.file_stem()?.to_string_lossy().to_lowercase();
    let mut best: Option<(u32, PathBuf)> = None;
    for file in std::fs::read_dir(logo.parent()?).ok()?.flatten() {
        let name = file.file_name().to_string_lossy().to_lowercase();
        let Some(kind) = name.strip_prefix(&stem).and_then(|r| r.strip_suffix(".png")) else { continue };
        if !(kind.is_empty() || kind.starts_with('.')) || kind.contains("contrast") || kind.contains("light")
        {
            continue;
        }
        let Ok((width, _)) = image::image_dimensions(file.path()) else { continue };
        let off = width.abs_diff(48) + if width < 40 { 500 } else { 0 };
        if best.as_ref().is_none_or(|(b, _)| off < *b) {
            best = Some((off, file.path()));
        }
    }
    std::fs::read(best?.1).ok().filter(|b| b.len() < 500_000)
}

fn to_data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}
