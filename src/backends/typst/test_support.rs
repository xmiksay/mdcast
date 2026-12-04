//! Helpers shared by the typst backend's subprocess tests.

/// Linux-only headcount via `/proc` — good enough to catch a leaked child in
/// CI without pulling in a process-listing crate. Returns 0 (never a false
/// failure) on any other target.
///
/// Only *direct children of this test process* count: a machine-wide count
/// flaked whenever an unrelated `sleep`/`typst` came or went mid-test.
/// `process::run_bounded` spawns the program itself (no shell in between),
/// and an unreaped zombie keeps its ppid, so a missing reap is still caught.
pub(crate) fn count_child_processes_named(name: &str) -> usize {
    #[cfg(target_os = "linux")]
    {
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return 0;
        };
        let me = std::process::id();
        entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().parse::<u32>().is_ok())
            .filter(|e| {
                std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim() == name)
            })
            .filter(|e| {
                std::fs::read_to_string(e.path().join("stat"))
                    .is_ok_and(|stat| parent_pid(&stat) == Some(me))
            })
            .count()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = name;
        0
    }
}

/// `comm` (field 2 of `/proc/<pid>/stat`) may itself contain spaces and `)`,
/// so the ppid is located after the *last* `)`: state is the first field
/// there, ppid the second.
#[cfg(target_os = "linux")]
fn parent_pid(stat: &str) -> Option<u32> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(target_os = "linux")]
mod tests {
    use super::*;

    #[test]
    fn parent_pid_skips_a_comm_holding_spaces_and_parens() {
        assert_eq!(parent_pid("42 (a) b (c)) S 7 42 42 0"), Some(7));
        assert_eq!(parent_pid("garbage"), None);
    }

    #[test]
    fn a_spawned_child_is_ours() {
        // `true`, not `sleep`: a sibling test counts `sleep` children. An
        // exited child stays readable as a zombie until `wait`.
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", child.id())).unwrap();
        child.wait().unwrap();
        assert_eq!(parent_pid(&stat), Some(std::process::id()));
    }
}

/// PostScript name of [`brand_source_sans`] — what a PDF embedding it names.
pub(crate) const BRAND_FACE_PS_NAME: &str = "MdcastBrandFace";

/// A "brand font" whose name table claims family `Source Sans 3`, Regular —
/// an exact-variant tie with the bundled face — but whose PostScript name is
/// [`BRAND_FACE_PS_NAME`], so a test can tell which one won. Built from
/// typst's bundled DejaVu Sans Mono (Book, 400, upright) with only its
/// `name` table replaced; no fixture file needed.
pub(crate) fn brand_source_sans() -> Vec<u8> {
    use usvg::fontdb;

    let mut db = fontdb::Database::new();
    for data in typst_assets::fonts() {
        db.load_font_data(data.to_vec());
    }
    let id = db
        .query(&fontdb::Query {
            families: &[fontdb::Family::Name("DejaVu Sans Mono")],
            ..Default::default()
        })
        .expect("typst bundles DejaVu Sans Mono");
    let base = db
        .with_face_data(id, |data, _| data.to_vec())
        .expect("face data");
    replace_name_table(
        &base,
        &name_table(&[
            (1, "Source Sans 3"),
            (2, "Regular"),
            (4, "Source Sans 3 Regular"),
            (6, BRAND_FACE_PS_NAME),
        ]),
    )
}

/// A format-0 `name` table: Windows / Unicode BMP / en-US, UTF-16BE.
fn name_table(records: &[(u16, &str)]) -> Vec<u8> {
    let strings: Vec<Vec<u8>> = records
        .iter()
        .map(|(_, s)| s.encode_utf16().flat_map(u16::to_be_bytes).collect())
        .collect();
    let storage_offset = 6 + 12 * records.len();
    let mut out = Vec::new();
    for v in [0u16, records.len() as u16, storage_offset as u16] {
        out.extend(v.to_be_bytes());
    }
    let mut offset = 0u16;
    for ((id, _), bytes) in records.iter().zip(&strings) {
        for v in [3u16, 1, 0x409, *id, bytes.len() as u16, offset] {
            out.extend(v.to_be_bytes());
        }
        offset += bytes.len() as u16;
    }
    strings.iter().for_each(|b| out.extend(b));
    out
}

/// Rebuilds an sfnt with its `name` table swapped for `name`; every other
/// table is copied as is (checksums recomputed, 4-byte aligned).
fn replace_name_table(font: &[u8], name: &[u8]) -> Vec<u8> {
    let u16_at = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]);
    let u32_at = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().expect("4 bytes"));
    let count = usize::from(u16_at(4));
    let tables: Vec<([u8; 4], Vec<u8>)> = (0..count)
        .map(|i| {
            let rec = 12 + 16 * i;
            let tag: [u8; 4] = font[rec..rec + 4].try_into().expect("tag");
            let (off, len) = (u32_at(rec + 8) as usize, u32_at(rec + 12) as usize);
            let data = if &tag == b"name" {
                name.to_vec()
            } else {
                font[off..off + len].to_vec()
            };
            (tag, data)
        })
        .collect();
    let mut out = font[..12].to_vec();
    let mut offset = 12 + 16 * count;
    let mut body = Vec::new();
    for (tag, data) in &tables {
        let mut padded = data.clone();
        padded.resize(data.len().div_ceil(4) * 4, 0);
        let checksum = padded.chunks(4).fold(0u32, |acc, c| {
            acc.wrapping_add(u32::from_be_bytes(c.try_into().expect("4")))
        });
        out.extend(tag);
        out.extend(checksum.to_be_bytes());
        out.extend((offset as u32).to_be_bytes());
        out.extend((data.len() as u32).to_be_bytes());
        offset += padded.len();
        body.extend(padded);
    }
    out.extend(body);
    out
}

#[test]
fn brand_source_sans_claims_the_bundled_family() {
    let mut db = usvg::fontdb::Database::new();
    db.load_font_data(brand_source_sans());
    let face = db.faces().next().expect("parses");
    assert_eq!(face.families[0].0, "Source Sans 3");
    assert_eq!(face.post_script_name, BRAND_FACE_PS_NAME);
}
