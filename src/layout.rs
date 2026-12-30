//! Turns words plus detected regions into ordered Markdown.
use crate::geom::Rect;
use crate::models::{Models, Region};
use crate::pdf::{Ch, Page};

#[derive(Clone)]
pub struct Word { pub t: String, pub r: Rect }
struct Block { r: Rect, md: String, para: bool }

fn clean(c: char) -> Option<&'static str> {
    Some(match c { '\u{fb00}' => "ff", '\u{fb01}' => "fi", '\u{fb02}' => "fl", '\u{fb03}' => "ffi", '\u{fb04}' => "ffl", '\u{ad}' | '\u{2}' => "-", _ => return None })
}
pub fn words(chars: &[Ch]) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    let mut cur: Option<Word> = None;
    for ch in chars {
        if ch.c.is_whitespace() || (ch.c.is_control() && ch.c != '\u{2}') || ch.r.area() <= 0. { out.extend(cur.take()); continue; }
        if let Some(w) = &cur {
            let h = w.r.h().min(ch.r.h());
            let gap = ch.r.x0 - w.r.x1;
            let ov = w.r.y1.min(ch.r.y1) - w.r.y0.max(ch.r.y0);
            if gap > 0.3 * h || gap < -1.5 * h || ov < 0.3 * h { out.extend(cur.take()); }
        }
        let w = cur.get_or_insert(Word { t: String::new(), r: ch.r });
        match clean(ch.c) { Some(s) => w.t.push_str(s), None => w.t.push(ch.c) }
        w.r = w.r.union(&ch.r);
    }
    out.extend(cur);
    out
}
/// Groups words into lines, top to bottom, left to right.
fn lines(mut ws: Vec<Word>) -> Vec<Vec<Word>> {
    ws.sort_by(|a, b| a.r.cy().total_cmp(&b.r.cy()));
    let mut ls: Vec<(f32, f32, Vec<Word>)> = vec![];
    for w in ws {
        let hit = ls.iter_mut().rev().take(4).find(|l| {
            let ov = l.1.min(w.r.y1) - l.0.max(w.r.y0);
            ov > 0.5 * (l.1 - l.0).min(w.r.h())
        });
        match hit {
            Some(l) => { if w.r.h() > (l.1 - l.0) { l.0 = w.r.y0; l.1 = w.r.y1; } l.2.push(w) }
            None => ls.push((w.r.y0, w.r.y1, vec![w])),
        }
    }
    ls.into_iter().map(|mut l| { l.2.sort_by(|a, b| a.r.x0.total_cmp(&b.r.x0)); l.2 }).collect()
}
fn line_text(l: &[Word]) -> String { l.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ") }
/// Joins lines and repairs words that were split with a hyphen.
fn join(ls: impl Iterator<Item = String>) -> String {
    let mut o = String::new();
    for l in ls { glue(&mut o, &l); }
    o
}
fn glue(o: &mut String, l: &str) {
    let lower = l.chars().next().is_some_and(|c| c.is_lowercase());
    let mut e = o.chars().rev();
    if e.next() == Some('-') && e.next().is_some_and(|c| c.is_alphabetic()) && lower { o.pop(); } else if !o.is_empty() { o.push(' '); }
    o.push_str(l);
}
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }

/// Table from text positions only: rows are lines, columns are the vertical gaps shared by most rows.
fn grid(ws: Vec<Word>) -> Option<Vec<Vec<String>>> {
    let ls = lines(ws);
    if ls.len() < 2 { return None; }
    let mut hs: Vec<f32> = ls.iter().flatten().map(|w| w.r.h()).collect();
    hs.sort_by(f32::total_cmp);
    let h = hs[hs.len() / 2];
    // merge words of one row into cells
    let rows: Vec<Vec<Word>> = ls.into_iter().map(|l| {
        let mut c: Vec<Word> = vec![];
        for w in l { match c.last_mut() { Some(p) if w.r.x0 - p.r.x1 < 0.7 * h => { p.t.push(' '); p.t.push_str(&w.t); p.r = p.r.union(&w.r); } _ => c.push(w) } }
        c
    }).collect();
    let (x0, x1) = rows.iter().flatten().fold((f32::MAX, f32::MIN), |a, w| (a.0.min(w.r.x0), a.1.max(w.r.x1)));
    let n = ((x1 - x0) as usize).max(1) + 1;
    let mut cov = vec![0u32; n];
    for r in rows.iter().filter(|r| r.len() > 1) { for c in r { for x in (c.r.x0 - x0) as usize..=((c.r.x1 - x0) as usize).min(n - 1) { cov[x] += 1; } } }
    let multi = rows.iter().filter(|r| r.len() > 1).count() as u32;
    if multi < 2 { return None; }
    let lim = multi / 12;
    let (mut cuts, mut i) = (vec![], 0);
    while i < n { if cov[i] <= lim { let s = i; while i < n && cov[i] <= lim { i += 1; } if s > 0 && i < n && (i - s) as f32 > 0.25 * h { cuts.push(x0 + (s + i) as f32 / 2.); } } else { i += 1; } }
    if cuts.is_empty() { return None; }
    Some(rows.into_iter().map(|r| {
        let mut o = vec![String::new(); cuts.len() + 1];
        for c in r { let k = cuts.iter().filter(|x| c.r.cx() > **x).count(); if !o[k].is_empty() { o[k].push(' '); } o[k].push_str(&c.t); }
        o
    }).collect())
}
fn grid_html(g: &[Vec<String>]) -> String {
    let mut s = String::from("<table>\n");
    for r in g { s.push_str("<tr>"); for c in r { s.push_str("<td>"); s.push_str(&esc(c)); s.push_str("</td>"); } s.push_str("</tr>\n"); }
    s + "</table>"
}
fn model_table(m: &mut Models, pg: &Page, r: &Rect, ws: &[Word], env: &dyn Fn(&str, f32) -> f32) -> Option<(String, f32)> {
    let pad = env("TPAD", 0.);
    let t = m.table(&pg.img, &r.pad(pad, pad));
    if t.cells.len() < 2 { return None; }
    let mut fill: Vec<Vec<Word>> = vec![vec![]; t.cells.len()];
    let mut inside_n = 0usize;
    for w in ws {
        let best = t.cells.iter().enumerate().map(|(i, c)| {
            let inside = c.inter(&w.r) / w.r.area().max(1.);
            let dx = (c.x0 - w.r.cx()).max(w.r.cx() - c.x1).max(0.); let dy = (c.y0 - w.r.cy()).max(w.r.cy() - c.y1).max(0.);
            (i, inside * 1e4 - dx - 3. * dy)
        }).max_by(|a, b| a.1.total_cmp(&b.1))?;
        if t.cells[best.0].pad(2., 2.).has(w.r.cx(), w.r.cy()) { inside_n += 1; }
        fill[best.0].push(w.clone());
    }
    // cells holding wide gaps or stacked numbers mean the model merged columns or rows
    let mut hs: Vec<f32> = ws.iter().map(|w| w.r.h()).collect();
    hs.sort_by(f32::total_cmp);
    let h = hs[hs.len() / 2];
    let used = fill.iter().filter(|f| !f.is_empty()).count().max(1);
    let bad: usize = fill.iter().filter(|f| f.len() > 1).map(|f| {
        let ls = lines(f.clone());
        let gaps = ls.iter().any(|l| l.windows(2).any(|p| p[1].r.x0 - p[0].r.x1 > 1.3 * h));
        let num = ls.iter().filter(|l| l.iter().all(|w| w.t.chars().any(|c| c.is_ascii_digit()) && !w.t.chars().any(|c| c.is_alphabetic()))).count();
        (gaps || num > 1) as usize
    }).sum();
    let bad = bad as f32 / used as f32;
    let mut cells = fill.into_iter().map(|f| esc(&join(lines(f).iter().map(|l| line_text(l)))));
    let mut s = String::from("<table>");
    let mut open = false;
    for k in &t.tokens {
        match k.as_str() {
            "<td></td>" => { s.push_str("<td>"); s.push_str(&cells.next().unwrap_or_default()); s.push_str("</td>"); }
            "<td" => { s.push_str(k); open = true; }
            ">" if open => { s.push('>'); s.push_str(&cells.next().unwrap_or_default()); open = false; }
            _ => s.push_str(k),
        }
    }
    if std::env::var("DEBUG").is_ok() { eprintln!("table bad {bad:.2} score {:.3} inside {:.2} cells {}", t.score, inside_n as f32 / ws.len().max(1) as f32, t.cells.len()); }
    Some((s + "</table>", 1. - bad))
}
/// Reading order: split into columns where a clear vertical gap exists, otherwise into rows.
fn order(ix: Vec<usize>, b: &[Block], pw: f32, out: &mut Vec<usize>) {
    if ix.len() <= 1 { out.extend(ix); return; }
    if let Some(x) = vcut(&ix, b, pw) {
        let (l, r): (Vec<_>, Vec<_>) = ix.into_iter().partition(|&i| b[i].r.cx() < x);
        order(l, b, pw, out); order(r, b, pw, out); return;
    }
    let mut s = ix.clone();
    s.sort_by(|&i, &j| b[i].r.y0.total_cmp(&b[j].r.y0));
    let mut strips: Vec<Vec<usize>> = vec![];
    let mut end = f32::MIN;
    for i in s { let q = &b[i].r; let sl = (q.h() * 0.2).min(pw * 0.006); if q.y0 + sl >= end { strips.push(vec![]); } strips.last_mut().unwrap().push(i); end = end.max(q.y1); }
    if strips.len() == 1 {
        let mut s = strips.pop().unwrap();
        s.sort_by(|&i, &j| (b[i].r.y0 + b[i].r.x0 * 0.2).total_cmp(&(b[j].r.y0 + b[j].r.x0 * 0.2)));
        out.extend(s); return;
    }
    let mut cur = strips.remove(0);
    for t in strips {
        let mut m = cur.clone(); m.extend(&t);
        if vcut(&m, b, pw).is_some() { cur = m; } else { order_or(cur, b, pw, out); cur = t; }
    }
    order_or(cur, b, pw, out);
}
fn order_or(ix: Vec<usize>, b: &[Block], pw: f32, out: &mut Vec<usize>) { order(ix, b, pw, out) }
fn vcut(ix: &[usize], b: &[Block], pw: f32) -> Option<f32> {
    let mut v: Vec<(f32, f32)> = ix.iter().map(|&i| { let s = (b[i].r.w() * 0.02).min(pw * 0.005); (b[i].r.x0 + s, b[i].r.x1 - s) }).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut end = v[0].1;
    let mut best: Option<(f32, f32)> = None;
    for &(a, c) in &v[1..] { let g = a - end; if g > pw * 0.004 && best.is_none_or(|x| g > x.0) { best = Some((g, (a + end) / 2.)); } end = end.max(c); }
    best.map(|x| x.1)
}
const SKIP: [&str; 6] = ["header", "footer", "number", "header_image", "footer_image", "seal"];

pub fn markdown(pg: &Page, ws: Vec<Word>, mut regs: Vec<Region>, m: &mut Models) -> String {
    let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    regs.retain(|r| r.score >= if r.label == "table" { env("TCUT", 0.45) } else { env("CUT", 0.35) });
    regs.sort_by(|a, b| b.score.total_cmp(&a.score));
    // drop boxes that mostly repeat a better one
    let mut keep: Vec<Region> = vec![];
    for r in regs {
        if keep.iter().any(|k| k.r.inter(&r.r) > 0.7 * r.r.area().min(k.r.area()) && !(["image", "chart"].contains(&k.label))) { continue; }
        keep.push(r);
    }
    keep.retain(|r| !["image", "chart"].contains(&r.label));
    let (mt, mb) = (env("MT", 0.07) * pg.h, (1. - env("MB", 0.07)) * pg.h);
    let margin = |r: &Rect| r.y1 < mt || r.y0 > mb;
    let mut bins: Vec<Vec<Word>> = vec![vec![]; keep.len()];
    let mut loose = vec![];
    for w in ws {
        let hit = keep.iter().enumerate().filter(|(_, k)| k.r.pad(3., 3.).has(w.r.cx(), w.r.cy())).min_by(|a, b| a.1.r.area().total_cmp(&b.1.r.area())).map(|x| x.0);
        match hit { Some(i) => bins[i].push(w), None => loose.push(w) }
    }
    // text that only exists as a picture: read it with OCR
    for (k, b) in keep.iter().zip(bins.iter_mut()) {
        if b.is_empty() && !SKIP.contains(&k.label) && k.r.area() > 400. {
            let (im, x, y) = pg.img.sub(&k.r.pad(4., 4.));
            *b = m.ocr(&im, 1600.).into_iter().map(|l| Word { t: l.t, r: Rect { x0: l.r.x0 + x, y0: l.r.y0 + y, x1: l.r.x1 + x, y1: l.r.y1 + y } }).collect();
        }
    }
    let mut bl: Vec<Block> = vec![];
    for (k, b) in keep.iter().zip(bins) {
        if b.is_empty() || SKIP.contains(&k.label) { continue; }
        if k.label != "table" && margin(&k.r) { continue; }
        let r = b.iter().skip(1).fold(b[0].r, |a, w| a.union(&w.r));
        if k.label == "table" {
            // the table model is better overall; the grid wins where the model lost track of the page
            let md = match model_table(m, pg, &k.r, &b, &env) {
                Some((t, q)) if q >= env("TQ", 0.9) => Some(t),
                o => grid(b.clone()).map(|g| grid_html(&g)).or(o.map(|x| x.0)),
            };
            if let Some(md) = md { bl.push(Block { r, md, para: false }); continue; }
        }
        let t = join(lines(b).iter().map(|l| line_text(l)));
        let (md, para) = match k.label { "doc_title" => (format!("# {t}"), false), "paragraph_title" => (format!("## {t}"), false), _ => (t, false) };
        bl.push(Block { r, md, para });
    }
    // words outside every region become their own line blocks
    let mut run: Option<Word> = None;
    let mut flush = |w: Option<Word>| if let Some(w) = w && !margin(&w.r) { bl.push(Block { r: w.r, md: w.t, para: true }) };
    for w in loose {
        match &mut run {
            Some(p) if { let h = p.r.h().min(w.r.h()); (w.r.x0 - p.r.x1).abs() < 1.2 * h && p.r.y1.min(w.r.y1) - p.r.y0.max(w.r.y0) > 0.4 * h } => { p.t.push(' '); p.t.push_str(&w.t); p.r = p.r.union(&w.r); }
            _ => { flush(run.take()); run = Some(w); }
        }
    }
    flush(run);
    let mut ix = vec![];
    order((0..bl.len()).collect(), &bl, pg.w, &mut ix);
    let mut o = String::new();
    let mut prev: Option<usize> = None;
    for i in ix {
        let b = &bl[i];
        if b.md.trim().is_empty() { continue; }
        if prev.is_some_and(|p| bl[p].para && b.para && b.r.y0 - bl[p].r.y1 < b.r.h()) { glue(&mut o, &b.md); } else { if !o.is_empty() { o.push_str("\n\n"); } o.push_str(&b.md); }
        prev = Some(i);
    }
    o
}
