//! Private Google Fonts collection for DirectWrite. The bytes live in the
//! executable, so portable builds do not require font installation or a cache
//! directory. Only selected families create DirectWrite objects.
use crate::model::FONTS;
use std::cell::OnceCell;
use windows::{
    Win32::Graphics::DirectWrite::*,
    core::{HSTRING, Interface, Result},
};

pub const PAIRS: [(&str, usize, usize); 6] = [
    ("Gallery", 10, 16),
    ("Modern", 11, 17),
    ("Soft", 12, 18),
    ("Technical", 13, 19),
    ("Print", 14, 20),
    ("Minimal", 15, 21),
];

const FIRST: usize = 10;
const FILES: [&[&[u8]]; FONTS.len() - FIRST] = [
    &[include_bytes!("../assets/fonts/bodonimoda.ttf")],
    &[include_bytes!("../assets/fonts/spacegrotesk.ttf")],
    &[include_bytes!("../assets/fonts/outfit.ttf")],
    &[
        include_bytes!("../assets/fonts/spacemono.ttf"),
        include_bytes!("../assets/fonts/spacemono-bold.ttf"),
    ],
    &[include_bytes!("../assets/fonts/fraunces.ttf")],
    &[include_bytes!("../assets/fonts/jost.ttf")],
    &[include_bytes!("../assets/fonts/manrope.ttf")],
    &[include_bytes!("../assets/fonts/dmsans.ttf")],
    &[include_bytes!("../assets/fonts/nunitosans.ttf")],
    &[include_bytes!("../assets/fonts/ibmplexsans.ttf")],
    &[include_bytes!("../assets/fonts/sourcesans3.ttf")],
    &[include_bytes!("../assets/fonts/inter.ttf")],
];

pub fn paired(display: &str) -> &'static str {
    PAIRS
        .iter()
        .find(|(_, primary, _)| FONTS[*primary].eq_ignore_ascii_case(display))
        .map_or("Segoe UI", |&(_, _, support)| FONTS[support])
}

// The runtime draws each frame into a fresh WIC target. Hold the loader and
// private collections on the drawing thread instead of reloading every second.
#[derive(Clone)]
pub(super) struct Family {
    pub name: HSTRING,
    pub collection: IDWriteFontCollection,
}

struct Library {
    factory: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
    families: [OnceCell<Option<Family>>; FILES.len()],
}

impl Library {
    fn new(factory: &IDWriteFactory) -> Result<Self> {
        unsafe {
            let factory: IDWriteFactory5 = factory.cast()?;
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            Ok(Self {
                factory,
                loader,
                families: Default::default(),
            })
        }
    }

    fn load(&self, index: usize) -> Result<Family> {
        unsafe {
            let builder = self.factory.CreateFontSetBuilder()?;
            for &bytes in FILES[index] {
                let file = self.loader.CreateInMemoryFontFileReference(
                    &self.factory,
                    bytes.as_ptr().cast(),
                    bytes.len() as u32,
                    None,
                )?;
                builder.AddFontFile(&file)?;
            }
            let set = builder.CreateFontSet()?;
            let collection: IDWriteFontCollection =
                self.factory.CreateFontCollectionFromFontSet(&set)?.cast()?;
            // One family per set. DirectWrite may append the optical size
            // to the WWS name of a variable font, e.g. "Bodoni Moda 11pt".
            let names = collection.GetFontFamily(0)?.GetFamilyNames()?;
            let length = names.GetStringLength(0)? as usize;
            let mut value = vec![0u16; length + 1];
            names.GetString(0, &mut value)?;
            let name = HSTRING::from_wide(&value[..length]);
            Ok(Family { name, collection })
        }
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        for family in &mut self.families {
            family.take();
        }
        unsafe {
            let _ = self.factory.UnregisterFontFileLoader(&self.loader);
        }
    }
}

thread_local! {
    static LIBRARY: OnceCell<Option<Library>> = const { OnceCell::new() };
}

pub(super) fn collection(factory: &IDWriteFactory, name: &str) -> Option<Family> {
    let index = FONTS[FIRST..]
        .iter()
        .position(|f| f.eq_ignore_ascii_case(name))?;
    LIBRARY.with(|cache| {
        let lib = cache.get_or_init(|| Library::new(factory).ok()).as_ref()?;
        lib.families[index]
            .get_or_init(|| lib.load(index).ok())
            .clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::BOOL;

    #[test]
    fn private_families_are_available_without_installation() {
        let factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap() };
        assert!(collection(&factory, "Segoe UI").is_none());
        for &(_, primary, support) in &PAIRS {
            assert_eq!(paired(FONTS[primary]), FONTS[support]);
            for index in [primary, support] {
                let name = FONTS[index];
                let fonts =
                    collection(&factory, name).unwrap_or_else(|| panic!("Could not load {name}"));
                let mut id = 0;
                let mut found = BOOL::default();
                unsafe {
                    fonts
                        .collection
                        .FindFamilyName(&fonts.name, &mut id, &mut found)
                        .unwrap();
                }
                assert!(found.as_bool(), "Family {name} is missing");
                unsafe {
                    let face = fonts
                        .collection
                        .GetFontFamily(id)
                        .unwrap()
                        .GetFirstMatchingFont(
                            DWRITE_FONT_WEIGHT_NORMAL,
                            DWRITE_FONT_STRETCH_NORMAL,
                            DWRITE_FONT_STYLE_NORMAL,
                        )
                        .unwrap();
                    for ch in "0123456789:ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars() {
                        assert!(
                            face.HasCharacter(ch as u32).unwrap().as_bool(),
                            "{name} lacks {ch}"
                        );
                    }
                }
                assert!(
                    fonts.name.to_string_lossy().starts_with(name),
                    "Unexpected font in slot {name}"
                );
            }
        }
    }
}
