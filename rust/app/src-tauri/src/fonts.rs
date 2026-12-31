//! The installed fonts for 设置 › 外观 › 字体. DirectWrite lists families, which is what the pages look a font up by; GDI
//! would name each weight as a font of its own.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Font {
    /// What is saved: the English name, which the pages find in every language.
    name: String,
    /// The name in the language of Tai.
    label: String,
}

/// Every installed font once, in no order.
#[tauri::command(async)]
pub fn list_fonts() -> Vec<Font> {
    #[cfg(windows)]
    return win::fonts(crate::lang::ui_code()).unwrap_or_else(|e| {
        log::warn!("list the installed fonts: {e}");
        Vec::new()
    });
    #[cfg(target_os = "macos")]
    return tai_core::macos::installed_fonts()
        .into_iter()
        .map(|(name, label)| Font { name, label })
        .collect();
    #[cfg(not(any(windows, target_os = "macos")))]
    return Vec::new();
}

/// The name to save and the one to show, from the names a font has: (locale, name). None = nothing to pick it by.
#[cfg_attr(not(windows), allow(dead_code))]
fn pick(names: &[(String, String)], ui: &str) -> Option<Font> {
    let names: Vec<_> = names.iter().filter(|(_, n)| !n.is_empty() && !n.starts_with('@')).collect();
    let speaks = |l: &str, lang: &str| l.split('-').next().is_some_and(|x| x.eq_ignore_ascii_case(lang.split('-').next().unwrap_or(lang)));
    let of = |lang: &str| {
        let same = names.iter().find(|(l, _)| l.eq_ignore_ascii_case(lang));
        same.or_else(|| names.iter().find(|(l, _)| speaks(l, lang))).map(|(_, n)| n.clone())
    };
    let name = of("en-us").or_else(|| names.first().map(|(_, n)| n.clone()))?;
    Some(Font { label: of(ui).unwrap_or_else(|| name.clone()), name })
}

#[cfg(windows)]
mod win {
    use super::{pick, Font};
    use std::collections::HashSet;
    use windows::core::Result;
    use windows::Win32::Graphics::DirectWrite::{DWriteCreateFactory, IDWriteFactory, IDWriteLocalizedStrings, DWRITE_FACTORY_TYPE_SHARED};

    pub fn fonts(ui: &str) -> Result<Vec<Font>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut all = None;
            factory.GetSystemFontCollection(&mut all, false)?;
            let Some(all) = all else { return Ok(out) };
            for i in 0..all.GetFontFamilyCount() {
                // A font that is just being removed has no names any more.
                let Ok(names) = all.GetFontFamily(i).and_then(|f| f.GetFamilyNames()).and_then(|n| read(&n)) else { continue };
                out.extend(pick(&names, ui).filter(|f| seen.insert(f.name.to_lowercase())));
            }
        }
        Ok(out)
    }

    unsafe fn read(names: &IDWriteLocalizedStrings) -> Result<Vec<(String, String)>> {
        let text = |len: u32, get: &dyn Fn(&mut [u16]) -> Result<()>| {
            // The length is without the 0 at the end.
            let mut buf = vec![0; len as usize + 1];
            get(&mut buf).map(|()| String::from_utf16_lossy(&buf[..len as usize]).trim().to_string())
        };
        (0..names.GetCount())
            .map(|i| {
                let locale = text(names.GetLocaleNameLength(i)?, &|b| names.GetLocaleName(i, b))?;
                Ok((locale, text(names.GetStringLength(i)?, &|b| names.GetString(i, b))?))
            })
            .collect()
    }
}
