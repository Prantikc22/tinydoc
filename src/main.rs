mod geom;
mod layout;
mod math;
mod models;
mod pdf;
use std::{fs, path::{Path, PathBuf}, time::Instant};

fn convert(p: &pdf::Pdf, m: &mut models::Models, path: &str) -> Result<String, String> {
    let env = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut out = vec![];
    p.pages(path, env("SIDE", 2000.), |pg| {
        models::mem("pdf");
        let scan = pg.is_scan();
        let mut regs = m.layout(&pg.img);
        let has_math = !scan && math::present(&pg.chars);
        let tables: Vec<_> = regs.iter().filter(|r| r.label == "table" && r.score > 0.45).map(|r| r.r).collect();
        regs.retain(|r| r.label != "formula" || !tables.iter().any(|t| t.has(r.r.cx(), r.r.cy())));
        if has_math { regs.retain_mut(|r| r.label != "formula" || math::standalone(&pg.chars, &r.r).map(|b| r.r = b).is_some()); }
        let pick = |l: &str, q: f32| regs.iter().filter(|r| r.label == l && r.score > q).map(|r| r.r).collect::<Vec<_>>();
        let ws = if scan { m.ocr(&pg.img, env("DET", 2200.)).into_iter().map(|l| layout::Word { t: l.t, r: l.r }).collect() }
            else if has_math { math::words(&pg.chars, &pg.rules, &pick("formula", 0.35), &pick("table", 0.45), layout::words) }
            else { layout::words(&pg.chars) };
        models::mem("layout");
        if std::env::var("DEBUG").is_ok() { eprintln!("scan={scan} cover={:.2} words={}", pg.image_cover, ws.len()); for r in &regs { if r.score > 0.3 { eprintln!("{:16}{:.2} {:?}", r.label, r.score, r.r); } } }
        out.push(layout::markdown(&pg, ws, regs, m));
    })?;
    Ok(out.join("\n\n"))
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() || a[0] == "--help" || a[0] == "-h" {
        println!("tinydoc {}: PDF to Markdown and LaTeX\n\nusage: tinydoc file.pdf file.md\n       tinydoc file.pdf > file.md", env!("CARGO_PKG_VERSION"));
        return;
    }
    if a[0] == "--version" { println!("tinydoc {}", env!("CARGO_PKG_VERSION")); return; }
    let th = std::env::var("THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let (p, mut m) = (pdf::Pdf::new(), models::Models::new(th));
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [f] => match convert(&p, &mut m, f) { Ok(s) => println!("{s}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } },
        [f, o] if f != "--batch" => {
            if o.to_lowercase().ends_with(".pdf") { eprintln!("the second file is the output, so it can't be a PDF: {o}"); std::process::exit(1) }
            if let Err(e) = convert(&p, &mut m, f).and_then(|s| fs::write(o, s + "\n").map_err(|e| format!("cannot write {o}: {e}"))) { eprintln!("{e}"); std::process::exit(1) }
        }
        // benchmark helper: --batch list.txt src_dir out_dir shard shards
        ["--batch", list, src, out, i, n] => {
            let (i, n): (usize, usize) = (i.parse().unwrap(), n.parse().unwrap());
            for f in fs::read_to_string(list).unwrap().lines().skip(i).step_by(n) {
                let o: PathBuf = Path::new(out).join(format!("{}_pg1_repeat1.md", f.trim_end_matches(".pdf")));
                fs::create_dir_all(o.parent().unwrap()).unwrap();
                let t = Instant::now();
                let s = convert(&p, &mut m, Path::new(src).join(f).to_str().unwrap()).unwrap_or_else(|e| { eprintln!("{e}"); String::new() });
                fs::write(o, s).unwrap();
                println!("{f}\t{:.3}", t.elapsed().as_secs_f32());
            }
        }
        _ => { eprintln!("usage: tinydoc file.pdf file.md"); std::process::exit(1) }
    }
}
