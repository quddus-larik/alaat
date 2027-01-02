use std::fs;
use std::path::Path;

use crate::error::{EngineError, Result};

/// Reads an OpenType (`.otf`) or TrueType (`.ttf`) font file from disk and extracts
/// its internal typographic/font family name from the SFNT `name` table.
pub fn read_font_family_from_file(path: &Path) -> Result<(String, Vec<u8>)> {
    let bytes = fs::read(path).map_err(|e| EngineError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let family = extract_font_family_name(&bytes).ok_or_else(|| {
        EngineError::Validation(format!(
            "Could not extract OpenType family name from font file '{}'",
            path.display()
        ))
    })?;
    Ok((family, bytes))
}

/// Pure-Rust SFNT (`ttf`/`otf`) `name` table parser.
/// Prefers `nameID = 16` (Typographic Family Name), falling back to `nameID = 1` (Font Family Name).
pub fn extract_font_family_name(data: &[u8]) -> Option<String> {
    if data.len() < 12 {
        return None;
    }
    let num_tables = read_u16_be(data, 4)? as usize;
    let mut name_offset = None;
    let mut name_len = 0usize;

    for i in 0..num_tables {
        let rec = 12 + i * 16;
        if rec + 16 > data.len() {
            break;
        }
        if &data[rec..rec + 4] == b"name" {
            let off = read_u32_be(data, rec + 8)? as usize;
            let len = read_u32_be(data, rec + 12)? as usize;
            name_offset = Some(off);
            name_len = len;
            break;
        }
    }

    let table_off = name_offset?;
    if table_off + 6 > data.len() {
        return None;
    }
    let table_end = (table_off + name_len).min(data.len());
    let table = &data[table_off..table_end];

    let count = read_u16_be(table, 2)? as usize;
    let string_storage_off = read_u16_be(table, 4)? as usize;

    let mut best_id16_win: Option<String> = None;
    let mut best_id16_any: Option<String> = None;
    let mut best_id1_win: Option<String> = None;
    let mut best_id1_any: Option<String> = None;

    for i in 0..count {
        let rec = 6 + i * 12;
        if rec + 12 > table.len() {
            break;
        }
        let platform_id = read_u16_be(table, rec)?;
        let encoding_id = read_u16_be(table, rec + 2)?;
        let language_id = read_u16_be(table, rec + 4)?;
        let name_id = read_u16_be(table, rec + 6)?;
        let length = read_u16_be(table, rec + 8)? as usize;
        let offset = read_u16_be(table, rec + 10)? as usize;

        if name_id != 1 && name_id != 16 {
            continue;
        }

        let str_start = string_storage_off + offset;
        let str_end = str_start + length;
        if str_end > table.len() || length == 0 {
            continue;
        }
        let raw = &table[str_start..str_end];

        let decoded = match platform_id {
            // Unicode (0) or Windows (3) -> UTF-16BE
            0 | 3 => decode_utf16_be(raw),
            // Macintosh (1) Roman (0) -> ASCII/Latin
            1 if encoding_id == 0 => Some(
                raw.iter()
                    .map(|&b| if b.is_ascii() { b as char } else { '?' })
                    .collect::<String>(),
            ),
            _ => None,
        };

        let Some(text) = decoded.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
            continue;
        };

        let is_win_en = platform_id == 3 && (language_id == 0x0409 || encoding_id == 1);
        match (name_id, is_win_en) {
            (16, true) if best_id16_win.is_none() => best_id16_win = Some(text),
            (16, false) if best_id16_any.is_none() => best_id16_any = Some(text),
            (1, true) if best_id1_win.is_none() => best_id1_win = Some(text),
            (1, false) if best_id1_any.is_none() => best_id1_any = Some(text),
            _ => {}
        }
    }

    best_id16_win
        .or(best_id16_any)
        .or(best_id1_win)
        .or(best_id1_any)
}

fn decode_utf16_be(bytes: &[u8]) -> Option<String> {
    if bytes.len() % 2 != 0 {
        return None;
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16(&units).ok()
}

fn read_u16_be(buf: &[u8], idx: usize) -> Option<u16> {
    let b = buf.get(idx..idx + 2)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

fn read_u32_be(buf: &[u8], idx: usize) -> Option<u32> {
    let b = buf.get(idx..idx + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}
