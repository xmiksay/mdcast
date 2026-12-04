//! The font set glyphs are outlined with: typst's bundled fonts, mdcast's
//! own bundled faces (`embedded/fonts/`, issue #121) and the render's
//! declared fonts — never system fonts, so output doesn't depend on the
//! host. The same set the compile itself sees, in both compiler modes (the
//! outline child is this binary, so it reads the same embedded faces).

use std::sync::{Arc, OnceLock};

use usvg::fontdb;

/// The family a `<text>` with no `font-family` gets (`Options::font_family`)
/// and what `sans-serif` maps to: the bundled body face of the built-in
/// layouts, so diagram labels match the text around them.
pub(super) const DEFAULT_FAMILY: &str = "Source Sans 3";
/// What generic `serif` maps to — typst's own default text font. usvg's
/// default selector appends `serif` to every query, so this is also where a
/// `font-family` naming nothing we have (and no generic) ends up: it still
/// outlines, as typst would fall back to its default font, instead of
/// silently vanishing. Kept a serif because an SVG asking for `serif`
/// should get one.
pub(super) const SERIF_FAMILY: &str = "Libertinus Serif";
pub(super) const MONOSPACE_FAMILY: &str = "Source Code Pro";

/// The per-render font set: the database plus the family unmatched and
/// generic `font-family` names resolve to.
pub(super) struct Fonts {
    pub db: Arc<fontdb::Database>,
    pub family: String,
}

/// typst's SVG text falls back to the text font active where the image
/// appears, which we can't know here; the first declared (brand) font stands
/// in for it as every generic family and the no-match fallback — otherwise a
/// branded render's diagram labels would come out in the bundled faces.
///
/// A declared font must win over a bundled face of the same family and
/// variant (as it does in the compile), but fontdb's `query` keeps the first
/// face on an exact tie and the bundled ones are loaded first — so a bundled
/// face is removed when a declared face matches it exactly (family, style,
/// weight, stretch). Other variants stay: a brand declaring only a Regular
/// still gets the bundled Bold for bold labels, as typst would.
pub(super) fn font_db(fonts: &[&[u8]]) -> Fonts {
    let bundled = bundled_font_db();
    let Some(first) = fonts.first() else {
        return Fonts {
            db: bundled.clone(),
            family: DEFAULT_FAMILY.to_string(),
        };
    };
    let mut db = (**bundled).clone();
    let mut declared = fontdb::Database::new();
    for font in fonts {
        declared.load_font_data(font.to_vec());
    }
    let shadowed: Vec<fontdb::ID> = db
        .faces()
        .filter(|face| declared.faces().any(|d| same_variant(face, d)))
        .map(|face| face.id)
        .collect();
    for id in shadowed {
        db.remove_face(id);
    }
    for font in fonts {
        db.load_font_data(font.to_vec());
    }
    let family = family_name(first).unwrap_or_else(|| DEFAULT_FAMILY.to_string());
    db.set_serif_family(family.clone());
    db.set_sans_serif_family(family.clone());
    db.set_cursive_family(family.clone());
    db.set_fantasy_family(family.clone());
    Fonts {
        db: Arc::new(db),
        family,
    }
}

/// Exact-name family overlap (as `query` compares) and the same variant.
fn same_variant(a: &fontdb::FaceInfo, b: &fontdb::FaceInfo) -> bool {
    a.style == b.style
        && a.weight == b.weight
        && a.stretch == b.stretch
        && a.families
            .iter()
            .any(|(n, _)| b.families.iter().any(|(m, _)| m == n))
}

pub(super) fn family_name(font: &[u8]) -> Option<String> {
    let mut db = fontdb::Database::new();
    db.load_font_data(font.to_vec());
    let face = db.faces().next()?;
    face.families
        .iter()
        .find(|f| f.1 == fontdb::Language::English_UnitedStates)
        .or(face.families.first())
        .map(|f| f.0.clone())
}

/// Identical on every render, so built once per process.
pub(super) fn bundled_font_db() -> &'static Arc<fontdb::Database> {
    static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        for data in typst_assets::fonts() {
            db.load_font_source(fontdb::Source::Binary(Arc::new(data)));
        }
        for (_, data) in crate::assets::bundled_fonts() {
            db.load_font_source(fontdb::Source::Binary(Arc::new(data.clone())));
        }
        db.set_serif_family(SERIF_FAMILY);
        db.set_sans_serif_family(DEFAULT_FAMILY);
        db.set_monospace_family(MONOSPACE_FAMILY);
        Arc::new(db)
    })
}
