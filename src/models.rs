use crate::geom::{Img, Rect};
use ort::{session::Session, value::Tensor};
// Pinned to 1.30.1: 1.31 and 1.32 return wrong results for det.onnx on an Apple M2.
#[cfg(target_os = "macos")]
static ORT: &[u8] = include_bytes!("../packed/libonnxruntime.dylib.zst");
#[cfg(target_os = "linux")]
static ORT: &[u8] = include_bytes!("../packed/libonnxruntime.so.zst");
#[cfg(target_os = "windows")]
static ORT: &[u8] = include_bytes!("../packed/onnxruntime.dll.zst");
static LAYOUT: &[u8] = include_bytes!("../packed/layout.onnx.zst");
static DET: &[u8] = include_bytes!("../packed/det.onnx.zst");
static REC: &[u8] = include_bytes!("../packed/rec.onnx.zst");
static SLA: &[u8] = include_bytes!("../packed/slanet.onnx.zst");
static REC_D: &str = include_str!("../assets/rec.txt");
static SLA_D: &str = include_str!("../assets/slanet.txt");
const LAYOUT_SIDE: usize = 640;
pub const LABELS: [&str; 23] = ["paragraph_title","image","text","number","abstract","content","figure_title","formula","table","table_title","reference","doc_title","footnote","header","algorithm","footer","seal","chart_title","chart","formula_number","header_image","footer_image","aside_text"];

pub struct Region { pub label: &'static str, pub score: f32, pub r: Rect }
pub struct Line { pub t: String, pub r: Rect }
pub struct Table { pub tokens: Vec<String>, pub cells: Vec<Rect>, pub score: f32 }
pub struct Models { threads: usize, small: f32, layout: Option<Session>, det: Option<Session>, rec: Option<Session>, sla: Option<Session>, rec_d: Vec<&'static str>, sla_d: Vec<String> }

static ENV: std::sync::OnceLock<ort::environment::Environment> = std::sync::OnceLock::new();
fn load(b: &[u8], n: usize) -> Session {
    let env = ENV.get_or_init(|| ort::init_from(crate::pdf::unpack("ort", ORT)).expect("load onnx runtime").with_telemetry(false).build().expect("onnx runtime"));
    Session::builder(env).map_err(|e| e.to_string()).and_then(|s| s.with_intra_threads(n).map_err(|e| e.to_string()))
        .and_then(|s| s.with_prepacking(std::env::var("PREPACK").is_ok()).map_err(|e| e.to_string()))
        .and_then(|s| s.with_memory_pattern(false).map_err(|e| e.to_string()))
        .and_then(|s| s.with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()]).map_err(|e| e.to_string()))
        .and_then(|mut s| s.commit_from_memory(&zstd::decode_all(b).expect("unpack model")).map_err(|e| e.to_string())).expect("load model")
}
/// HWC RGB 0..255 to normalised CHW. Paddle's own models were trained on BGR input.
fn chw(p: &[f32], w: usize, h: usize, mean: [f32; 3], std: [f32; 3], bgr: bool) -> Vec<f32> {
    let mut o = vec![0f32; w * h * 3];
    for i in 0..w * h { for c in 0..3 { o[c * w * h + i] = (p[i * 3 + if bgr { 2 - c } else { c }] / 255. - mean[c]) / std[c]; } }
    o
}
const M: [f32; 3] = [0.485, 0.456, 0.406];
const D: [f32; 3] = [0.229, 0.224, 0.225];
fn t(shape: [usize; 4], v: Vec<f32>) -> Tensor<f32> { Tensor::from_array((shape, v)).expect("tensor") }

/// Hands freed memory back to the system between steps, and prints the peak when DEBUG is set.
pub fn mem(step: &str) {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" { fn malloc_zone_pressure_relief(z: *mut std::ffi::c_void, goal: usize) -> usize; }
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" { fn malloc_trim(pad: usize) -> i32; }
        unsafe { malloc_trim(0) };
    }
    if std::env::var("DEBUG").is_err() { return; }
    #[cfg(unix)]
    {
        unsafe extern "C" { fn getrusage(who: i32, r: *mut [i64; 32]) -> i32; }
        let mut r = [0i64; 32];
        unsafe { getrusage(0, &mut r) };
        // macOS counts bytes, Linux counts kilobytes
        eprintln!("MEM {step:14} peak {} MB", r[4] / if cfg!(target_os = "macos") { 1048576 } else { 1024 });
    }
    #[cfg(not(unix))]
    eprintln!("MEM {step}");
}
impl Models {
    pub fn new(threads: usize) -> Self {
        let mut v = vec!["<sos>".to_string()];
        // the trained dictionary merges "<td>" and "</td>" into one token, placed last
        v.extend(SLA_D.lines().filter(|l| *l != "<td>").map(String::from));
        v.push("<td></td>".into());
        v.push("<eos>".into());
        Models { threads, small: std::env::var("SMALL").ok().and_then(|v| v.parse().ok()).unwrap_or(20.), layout: None, det: None, rec: None, sla: None, rec_d: REC_D.split('\n').collect(), sla_d: v }
    }
    pub fn layout(&mut self, im: &Img) -> Vec<Region> {
        let n = self.threads;
        let s = self.layout.get_or_insert_with(|| load(LAYOUT, n));
        let k = LAYOUT_SIDE;
        let full = Rect { x0: 0., y0: 0., x1: im.w as f32, y1: im.h as f32 };
        let x = chw(&im.crop(&full, k, k), k, k, M, D, false);
        let sf = Tensor::from_array(([1usize, 2], vec![k as f32 / im.h as f32, k as f32 / im.w as f32])).expect("tensor");
        let o = s.run(ort::inputs!["image" => t([1, 3, k, k], x), "scale_factor" => sf]).expect("layout");
        let (_, b) = o[0].try_extract_tensor::<f32>().expect("layout out");
        b.chunks_exact(6).filter(|c| c[0] >= 0. && (c[0] as usize) < 23)
            .map(|c| Region { label: LABELS[c[0] as usize], score: c[1], r: Rect { x0: c[2], y0: c[3], x1: c[4], y1: c[5] } }).collect()
    }
    /// Finds text lines, then reads each one.
    pub fn ocr(&mut self, im: &Img, side: f32) -> Vec<Line> {
        let mut boxes = self.find(im, 960f32.min(side));
        // small print: look again at higher resolution
        let mut hs: Vec<f32> = boxes.iter().map(|b| b.h()).collect();
        hs.sort_by(f32::total_cmp);
        let long = im.w.max(im.h) as f32;
        if let Some(h) = hs.get(hs.len() / 2) && h * (960. / long).min(1.) < self.small && long > 960. { boxes = self.find(im, side); }
        let mut out = vec![];
        mem("before read");
        for r in boxes { if let Some((t, c)) = self.read(im, &r) { if c > 0.5 && !t.trim().is_empty() { out.push(Line { t, r }); } } }
        mem("read");
        out
    }
    /// Text line boxes. Works in overlapping strips so memory does not grow with page size.
    fn find(&mut self, im: &Img, side: f32) -> Vec<Rect> {
        let n = self.threads;
        let k = (side / im.w.max(im.h) as f32).min(1.);
        let r32 = |v: usize| (((v as f32 * k) / 32.).round().max(1.) * 32.) as usize;
        let (w, h) = (r32(im.w), r32(im.h));
        let (sx, sy) = (im.w as f32 / w as f32, im.h as f32 / h as f32);
        let strip: usize = std::env::var("STRIP").ok().and_then(|v| v.parse().ok()).unwrap_or(384);
        const LAP: usize = 96;
        let s = self.det.get_or_insert_with(|| load(DET, n));
        let mut map = vec![0f32; w * h];
        let mut y = 0;
        loop {
            let e = (y + strip).min(h);
            let sh = e - y;
            let r = Rect { x0: 0., y0: y as f32 * sy, x1: im.w as f32, y1: e as f32 * sy };
            let x = chw(&im.crop(&r, w, sh), w, sh, M, D, true);
            let o = s.run(ort::inputs![t([1, 3, sh, w], x)]).expect("det");
            let (_, p) = o[0].try_extract_tensor::<f32>().expect("det out");
            let skip = if y == 0 { 0 } else { LAP / 2 };
            map[(y + skip) * w..e * w].copy_from_slice(&p[skip * w..sh * w]);
            if e == h { break; }
            y += strip - LAP;
        }
        mem("find");
        components(&map, w, h, sx, sy)
    }
    fn read(&mut self, im: &Img, r: &Rect) -> Option<(String, f32)> {
        let n = self.threads;
        if r.h() < 2. || r.w() < 2. { return None; }
        let w = ((r.w() / r.h() * 48.).round() as usize).clamp(24, 3200);
        let x = chw(&im.crop(r, w, 48), w, 48, [0.5; 3], [0.5; 3], true);
        let s = self.rec.get_or_insert_with(|| load(REC, n));
        let o = s.run(ort::inputs![t([1, 3, 48, w], x)]).expect("rec");
        let (sh, p) = o[0].try_extract_tensor::<f32>().expect("rec out");
        let c = sh[2] as usize;
        let d = &self.rec_d;
        let decode = |asian: bool| {
            let (mut s, mut last, mut sum, mut k) = (String::new(), 0, 0., 0);
            for row in p.chunks_exact(c) {
                let (i, v) = row.iter().enumerate().fold((0, f32::MIN), |a, (i, &v)| {
                    if v > a.1 && (asian || i == 0 || !d.get(i - 1).is_some_and(|t| t.chars().any(cjk))) { (i, v) } else { a }
                });
                if i != 0 && i != last { s.push_str(d.get(i - 1).copied().unwrap_or(" ")); sum += v; k += 1; }
                last = i;
            }
            (s, sum, k)
        };
        // a dash looks like the Chinese "one", so only trust such characters on lines that are mostly Chinese
        let mut r = decode(true);
        let n = r.0.chars().filter(|c| cjk(*c)).count();
        if n > 0 && n * 2 <= r.0.chars().count() { r = decode(false); }
        let (s, sum, k) = r;
        Some((s, if k > 0 { sum / k as f32 } else { 0. }))
    }
    pub fn table(&mut self, im: &Img, r: &Rect) -> Table {
        let n = self.threads;
        const K: usize = 488;
        let q = K as f32 / r.w().max(r.h());
        let (w, h) = (((r.w() * q) as usize).clamp(1, K), ((r.h() * q) as usize).clamp(1, K));
        let c = chw(&im.crop(r, w, h), w, h, M, D, true);
        let mut x = vec![0f32; K * K * 3];
        for ch in 0..3 { for y in 0..h { x[ch * K * K + y * K..][..w].copy_from_slice(&c[ch * w * h + y * w..][..w]); } }
        let s = self.sla.get_or_insert_with(|| load(SLA, n));
        let o = s.run(ort::inputs![t([1, 3, K, K], x)]).expect("table");
        let (a, b) = (o[0].try_extract_tensor::<f32>().expect("t0"), o[1].try_extract_tensor::<f32>().expect("t1"));
        let (loc, pr) = if a.0[2] == 8 { (a.1, b) } else { (b.1, a) };
        let nc = pr.0[2] as usize;
        let (mut tokens, mut cells, mut sum) = (vec![], vec![], 0.);
        for (i, row) in pr.1.chunks_exact(nc).enumerate() {
            let (j, v) = row.iter().enumerate().fold((0, f32::MIN), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
            let tk = self.sla_d.get(j).cloned().unwrap_or_default();
            if tk == "<eos>" { break; }
            if tk == "<sos>" { continue; }
            sum += v;
            if tk == "<td></td>" || tk == "<td" {
                let l = &loc[i * 8..i * 8 + 8];
                let xs = [l[0], l[2], l[4], l[6]]; let ys = [l[1], l[3], l[5], l[7]];
                let mn = |v: &[f32]| v.iter().cloned().fold(f32::MAX, f32::min);
                let mx = |v: &[f32]| v.iter().cloned().fold(f32::MIN, f32::max);
                let kk = K as f32 / q;
                cells.push(Rect { x0: r.x0 + mn(&xs) * kk, y0: r.y0 + mn(&ys) * kk, x1: r.x0 + mx(&xs) * kk, y1: r.y0 + mx(&ys) * kk });
            }
            tokens.push(tk);
        }
        mem("table");
        let score = sum / tokens.len().max(1) as f32;
        Table { tokens, cells, score }
    }
}
/// Connected areas of the text map, grown back to full letter height.
fn cjk(c: char) -> bool { ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{3400}'..='\u{9fff}').contains(&c) }
const TH: f32 = 0.2;
fn components(p: &[f32], w: usize, h: usize, sx: f32, sy: f32) -> Vec<Rect> {
    let mut seen = vec![false; w * h];
    let mut out = vec![];
    let mut st = vec![];
    for i in 0..w * h {
        if seen[i] || p[i] < TH { continue; }
        let (mut x0, mut y0, mut x1, mut y1, mut n, mut s) = (w, h, 0, 0, 0usize, 0f32);
        seen[i] = true; st.push(i);
        while let Some(j) = st.pop() {
            let (x, y) = (j % w, j / w);
            x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y); n += 1; s += p[j];
            for (a, b) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if a < w && b < h && !seen[b * w + a] && p[b * w + a] >= TH { seen[b * w + a] = true; st.push(b * w + a); }
            }
        }
        if n < 6 || s / (n as f32) < 0.45 { continue; }
        let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
        let d = bw * bh * 1.4 / (2. * (bw + bh));
        out.push(Rect { x0: ((x0 as f32 - d) * sx).max(0.), y0: ((y0 as f32 - d) * sy).max(0.), x1: ((x1 as f32 + 1. + d) * sx).min(w as f32 * sx), y1: ((y1 as f32 + 1. + d) * sy).min(h as f32 * sy) });
    }
    out
}
