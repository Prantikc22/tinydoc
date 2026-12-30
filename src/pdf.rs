#![allow(unused_unsafe)]
//! Minimal PDFium binding. The library is embedded and unpacked to a temp file on first run.
use crate::geom::{Img, Rect};
use libloading::Library;
use std::ffi::{c_char, c_double, c_float, c_int, c_uint, c_ulong, c_void};
type P = *mut c_void;
#[cfg(target_os = "macos")]
static LIB: &[u8] = include_bytes!("../packed/libpdfium.dylib.zst");
#[cfg(target_os = "linux")]
static LIB: &[u8] = include_bytes!("../packed/libpdfium.so.zst");
#[cfg(target_os = "windows")]
static LIB: &[u8] = include_bytes!("../packed/pdfium.dll.zst");

pub struct Pdf { lib: Library }
#[derive(Clone)]
pub struct Ch { pub c: char, pub r: Rect, pub ink: Rect, pub oy: f32, pub size: f32, pub f: crate::math::F, pub bold: bool, pub cm: bool, pub stm: bool, pub sym: bool }
pub struct Page { pub w: f32, pub h: f32, pub chars: Vec<Ch>, pub image_cover: f32, pub rules: Vec<Rect>, pub img: Img }

impl Page {
    pub fn is_scan(&self) -> bool {
        let vis = self.chars.iter().filter(|c| !c.c.is_whitespace()).count();
        let bad = self.chars.iter().filter(|c| c.c == '\u{fffd}' || ('\u{e000}'..='\u{f8ff}').contains(&c.c) || c.c == '\0').count();
        vis < 30 || bad * 5 > vis || self.image_cover > 0.7
    }
}
macro_rules! f { ($s:expr, $n:literal, $t:ty) => { unsafe { *$s.lib.get::<$t>($n).expect("pdfium symbol") } }; }

/// Writes an embedded library to a temp file once, and returns its path.
pub fn unpack(name: &str, b: &[u8]) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("tinydoc-{name}-{}{}", b.len(), std::env::consts::DLL_SUFFIX));
    if !p.exists() {
        let t = p.with_extension(format!("{}", std::process::id()));
        std::fs::write(&t, zstd::decode_all(b).expect("unpack library")).expect("unpack library");
        if std::fs::rename(&t, &p).is_err() && !p.exists() { panic!("unpack library"); }
    }
    p
}
/// Quarter turns needed to make sideways text upright, judged by the direction letters advance.
fn turn(c: &[Ch]) -> c_int {
    let (mut x, mut y) = (0f32, 0f32);
    for w in c.windows(2) {
        if w[0].c.is_whitespace() || w[1].c.is_whitespace() { continue; }
        let (dx, dy) = (w[1].r.cx() - w[0].r.cx(), w[1].r.cy() - w[0].r.cy());
        if dx.abs() + dy.abs() < 60. { x += dx; y += dy; }
    }
    if y.abs() > 2. * x.abs() && y.abs() > 300. { if y > 0. { 3 } else { 1 } } else { 0 }
}
impl Pdf {
    pub fn new() -> Self {
        let p = unpack("pdfium", LIB);
        let s = Pdf { lib: unsafe { Library::new(&p).expect("load pdfium") } };
        unsafe { f!(s, b"FPDF_InitLibrary", unsafe extern "C" fn())() };
        s
    }
    /// Reads every page. `long_side` is the rendered size of the longer edge in pixels.
    pub fn pages(&self, path: &str, long_side: f32, mut each: impl FnMut(Page)) -> Result<(), String> {
        unsafe {
            // read the file here, so any path works on every system
            let data = std::fs::read(path).map_err(|e| format!("cannot open {path}: {e}"))?;
            let doc = f!(self, b"FPDF_LoadMemDocument64", unsafe extern "C" fn(*const u8, usize, *const c_char) -> P)(data.as_ptr(), data.len(), std::ptr::null());
            if doc.is_null() { return Err(format!("cannot open {path}")); }
            let n = f!(self, b"FPDF_GetPageCount", unsafe extern "C" fn(P) -> c_int)(doc);
            for i in 0..n {
                let pg = f!(self, b"FPDF_LoadPage", unsafe extern "C" fn(P, c_int) -> P)(doc, i);
                if pg.is_null() { continue; }
                let first = self.page(pg, long_side, 0);
                let r = turn(&first.chars);
                // scans are drawn larger, because every letter has to be read from pixels
                let side = if first.is_scan() { long_side.max(3000.) } else { long_side };
                each(if r == 0 && side == long_side { first } else { drop(first); self.page(pg, side, r) });
                f!(self, b"FPDF_ClosePage", unsafe extern "C" fn(P))(pg);
            }
            f!(self, b"FPDF_CloseDocument", unsafe extern "C" fn(P))(doc);
        }
        Ok(())
    }
    unsafe fn page(&self, pg: P, long_side: f32, rot: c_int) -> Page { unsafe {
        let pw = f!(self, b"FPDF_GetPageWidthF", unsafe extern "C" fn(P) -> c_float)(pg);
        let ph = f!(self, b"FPDF_GetPageHeightF", unsafe extern "C" fn(P) -> c_float)(pg);
        let (pw, ph) = if rot % 2 == 1 { (ph, pw) } else { (pw, ph) };
        let k = long_side / pw.max(ph).max(1.0);
        let (w, h) = ((pw * k).round().max(1.0) as c_int, (ph * k).round().max(1.0) as c_int);
        let p2d = f!(self, b"FPDF_PageToDevice", unsafe extern "C" fn(P, c_int, c_int, c_int, c_int, c_int, c_double, c_double, *mut c_int, *mut c_int) -> c_int);
        // x16 keeps sub-pixel precision, because PDFium returns whole numbers here
        let map = |l: f64, t: f64, r: f64, b: f64| {
            let (mut x0, mut y0, mut x1, mut y1) = (0, 0, 0, 0);
            p2d(pg, 0, 0, w * 16, h * 16, rot, l, t, &mut x0, &mut y0);
            p2d(pg, 0, 0, w * 16, h * 16, rot, r, b, &mut x1, &mut y1);
            Rect { x0: x0.min(x1) as f32 / 16., y0: y0.min(y1) as f32 / 16., x1: x0.max(x1) as f32 / 16., y1: y0.max(y1) as f32 / 16. }
        };
        let mut chars = vec![];
        let tp = f!(self, b"FPDFText_LoadPage", unsafe extern "C" fn(P) -> P)(pg);
        if !tp.is_null() {
            let n = f!(self, b"FPDFText_CountChars", unsafe extern "C" fn(P) -> c_int)(tp);
            let uni = f!(self, b"FPDFText_GetUnicode", unsafe extern "C" fn(P, c_int) -> c_uint);
            let bx = f!(self, b"FPDFText_GetLooseCharBox", unsafe extern "C" fn(P, c_int, *mut [c_float; 4]) -> c_int);
            let tight = f!(self, b"FPDFText_GetCharBox", unsafe extern "C" fn(P, c_int, *mut c_double, *mut c_double, *mut c_double, *mut c_double) -> c_int);
            let orig = f!(self, b"FPDFText_GetCharOrigin", unsafe extern "C" fn(P, c_int, *mut c_double, *mut c_double) -> c_int);
            let fsize = f!(self, b"FPDFText_GetFontSize", unsafe extern "C" fn(P, c_int) -> c_double);
            let mat = f!(self, b"FPDFText_GetMatrix", unsafe extern "C" fn(P, c_int, *mut [c_float; 6]) -> c_int);
            let info = f!(self, b"FPDFText_GetFontInfo", unsafe extern "C" fn(P, c_int, *mut u8, c_ulong, *mut c_int) -> c_ulong);
            let mut fonts: std::collections::HashMap<Vec<u8>, (crate::math::F, bool, bool, bool, bool)> = Default::default();
            let mut high = 0;
            let mut side = vec![];
            for i in 0..n {
                let mut u = uni(tp, i);
                // letters beyond the 16-bit range arrive as two halves
                if (0xd800..0xdc00).contains(&u) { high = u; continue; }
                if (0xdc00..0xe000).contains(&u) && high != 0 { u = 0x10000 + ((high - 0xd800) << 10) + (u - 0xdc00); }
                high = 0;
                let c = char::from_u32(u).unwrap_or('\u{fffd}');
                let mut b = [0f32; 4]; // left, top, right, bottom
                bx(tp, i, &mut b);
                let (mut l, mut r, mut bo, mut to, mut ox, mut oy) = (0., 0., 0., 0., 0., 0.);
                tight(tp, i, &mut l, &mut r, &mut bo, &mut to);
                orig(tp, i, &mut ox, &mut oy);
                let mut m = [0f32; 6];
                let scale = if mat(tp, i, &mut m) != 0 { m[2].hypot(m[3]) } else { 1. };
                side.push(rot == 0 && m[1].abs() > 2. * m[0].abs());
                let mut name = [0u8; 128];
                let len = info(tp, i, name.as_mut_ptr(), 128, std::ptr::null_mut()) as usize;
                let (f, bold, cm, stm, sym) = if len == 0 { (crate::math::F::Text, false, false, false, false) } else {
                    let key = &name[..len.min(128) - 1];
                    match fonts.get(key) { Some(v) => *v, None => {
                        let s = String::from_utf8_lossy(key).to_string();
                        let v = (crate::math::font_kind(&s), s.contains("Bold") || s.contains("CMBX") || s.contains("CMMIB") || s.contains("CMBSY"), s.contains("CMSY") || s.contains("CMBSY"), s.contains("stmary"), s.to_ascii_lowercase().contains("symbol") && !s.contains("Math"));
                        fonts.insert(key.to_vec(), v); v
                    } }
                };
                // spaces PDFium adds itself carry no font
                // unnamed Greek letters come back as raw codes of TeX's math italic font
                let c = if len > 0 && (0x0b..=0x1f).contains(&u) && String::from_utf8_lossy(&name[..len.min(128) - 1]).contains("CMMI") { "αβγδϵζηθικλμνξπρστυϕχ".chars().nth(u as usize - 0x0b).unwrap() } else { c };
                let blank = c.is_whitespace() && (f != crate::math::F::Ex || r - l < 0.01);
                let size = if len == 0 || blank { 0. } else { fsize(tp, i) as f32 * scale * k };
                chars.push(Ch { c, r: map(b[0] as f64, b[1] as f64, b[2] as f64, b[3] as f64), ink: map(l, to, r, bo), oy: map(ox, oy, ox, oy).y0, size, f, bold, cm, stm, sym });
            }
            // sideways stamps in the page margin, such as the one arXiv adds
            if side.iter().filter(|x| **x).count() * 5 < side.len() {
                let mut i = 0;
                chars.retain(|c: &Ch| { i += 1; !(side[i - 1] && (c.ink.x1 < 0.08 * w as f32 || c.ink.x0 > 0.92 * w as f32)) });
            }
            f!(self, b"FPDFText_ClosePage", unsafe extern "C" fn(P))(tp);
        }
        let mut cover = 0f32;
        let mut rules = vec![];
        let no = f!(self, b"FPDFPage_CountObjects", unsafe extern "C" fn(P) -> c_int)(pg);
        for i in 0..no {
            let o = f!(self, b"FPDFPage_GetObject", unsafe extern "C" fn(P, c_int) -> P)(pg, i);
            let ty = f!(self, b"FPDFPageObj_GetType", unsafe extern "C" fn(P) -> c_int)(o);
            if ty == 2 {
                let (mut l, mut b, mut r, mut t) = (0f32, 0f32, 0f32, 0f32);
                f!(self, b"FPDFPageObj_GetBounds", unsafe extern "C" fn(P, *mut c_float, *mut c_float, *mut c_float, *mut c_float) -> c_int)(o, &mut l, &mut b, &mut r, &mut t);
                let q = map(l as f64, t as f64, r as f64, b as f64);
                if q.h() < 0.004 * long_side && q.w() > 2. * q.h() && q.w() > 0.002 * long_side { rules.push(q); }
            }
            if ty == 3 {
                let (mut l, mut b, mut r, mut t) = (0f32, 0f32, 0f32, 0f32);
                f!(self, b"FPDFPageObj_GetBounds", unsafe extern "C" fn(P, *mut c_float, *mut c_float, *mut c_float, *mut c_float) -> c_int)(o, &mut l, &mut b, &mut r, &mut t);
                let q = map(l as f64, t as f64, r as f64, b as f64);
                // some PDFs draw fraction bars as tiny pictures
                if q.h() < 0.004 * long_side && q.w() > 2. * q.h() && q.w() > 0.002 * long_side { rules.push(q); }
                let q = Rect { x0: q.x0.max(0.), y0: q.y0.max(0.), x1: q.x1.min(w as f32), y1: q.y1.min(h as f32) };
                cover += q.w().max(0.) * q.h().max(0.) / (w as f32 * h as f32);
            }
        }
        let bm = f!(self, b"FPDFBitmap_Create", unsafe extern "C" fn(c_int, c_int, c_int) -> P)(w, h, 0);
        f!(self, b"FPDFBitmap_FillRect", unsafe extern "C" fn(P, c_int, c_int, c_int, c_int, c_ulong) -> c_int)(bm, 0, 0, w, h, 0xFFFFFFFF);
        f!(self, b"FPDF_RenderPageBitmap", unsafe extern "C" fn(P, P, c_int, c_int, c_int, c_int, c_int, c_int))(bm, pg, 0, 0, w, h, rot, 0x01);
        let buf = f!(self, b"FPDFBitmap_GetBuffer", unsafe extern "C" fn(P) -> *const u8)(bm);
        let st = f!(self, b"FPDFBitmap_GetStride", unsafe extern "C" fn(P) -> c_int)(bm) as usize;
        let mut d = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h as usize { for x in 0..w as usize { let q = buf.add(y * st + x * 4); d.extend([*q.add(2), *q.add(1), *q]); } }
        f!(self, b"FPDFBitmap_Destroy", unsafe extern "C" fn(P))(bm);
        Page { w: w as f32, h: h as f32, chars, image_cover: cover, rules, img: Img { w: w as usize, h: h as usize, d } }
    } }
}
