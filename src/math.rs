//! Rebuilds LaTeX from the symbols, sizes and baselines stored in a PDF. No model involved.
use crate::geom::Rect;
use crate::layout::Word;
use crate::pdf::Ch;

#[derive(Clone, Copy, PartialEq, Debug)]
enum K { Ord, Op, Open, Close, Accent, Wide, Name, Frac }
#[derive(Clone, Debug)]
struct G { s: String, k: K, r: Rect, size: f32, oy: f32, tall: bool, roman: bool, style: &'static str }

/// Kind of math font, judged by name.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum F { Text, Italic, Math, Ex, Bb, Cal, Frak, Abx, AbxEx }
pub fn font_kind(n: &str) -> F {
    let n = n.rsplit('+').next().unwrap_or(n).to_ascii_lowercase();
    let has = |v: &[&str]| v.iter().any(|x| n.contains(x));
    if has(&["cmex", "mathextension", "extension", "txex", "esint", "euex"]) { return F::Ex; }
    if has(&["tex-mathx"]) { return F::AbxEx; }
    if has(&["tex-matha", "tex-mathb"]) { return F::Abx; }
    if has(&["msbm", "bbold", "blackboard", "dsrom", "bbm", "dsfont"]) { return F::Bb; }
    if has(&["eufm", "eufb"]) { return F::Frak; }
    if has(&["cmsy", "cmbsy", "eusm", "rsfs", "mathsymbols", "txsy", "calligra", "euscript"]) { return F::Cal; }
    if n.contains("mathematicalpi") { return F::Text; }
    if has(&["cmmi", "cmmib", "math", "msam", "txmi", "newtxmi", "stmary", "wasy", "symbol"]) { return F::Math; }
    if has(&["ital", "cmti", "sfti", "obli", "-it"]) { return F::Italic; }
    F::Text
}
/// Undoes Unicode's styled math letters: (plain letter, style).
fn plain(c: char) -> Option<(char, &'static str)> {
    let u = c as u32;
    if !(0x1d400..0x1d800).contains(&u) { return None; }
    let o = u - 0x1d400;
    if o < 0x2a4 {
        let (f, l) = (o / 52, o % 52);
        let ch = if l < 26 { b'A' + l as u8 } else { b'a' + (l - 26) as u8 } as char;
return Some((ch, match f { 0 | 2 => "\\mathbf", 3 | 4 => "\\mathcal", 5 | 7 => "\\mathfrak", 6 => "\\mathbb", _ => "" }));
    }
    if (0x1d6a8..0x1d7cc).contains(&u) {
        let l = (u - 0x1d6a8) % 58;
        let g = match l { 0..=24 => 0x391 + l, 25 => 0x2207, 26..=50 => 0x3b1 + l - 26, 51 => 0x2202, 52 => 0x3f5, 53 => 0x3d1, 54 => 0x3f0, 55 => 0x3d5, 56 => 0x3f1, _ => 0x3d6 };
        return char::from_u32(g).map(|g| (g, ""));
    }
    if u >= 0x1d7ce { return Some(((b'0' + ((u - 0x1d7ce) % 10) as u8) as char, "")); }
    None
}
fn sym(c: char) -> Option<(&'static str, K)> {
    use K::*;
    Some(match c {
        'α' => ("\\alpha", Ord), 'β' => ("\\beta", Ord), 'γ' => ("\\gamma", Ord), 'δ' => ("\\delta", Ord), 'ϵ' | 'ǫ' => ("\\epsilon", Ord), 'ε' => ("\\varepsilon", Ord),
        'ζ' => ("\\zeta", Ord), 'η' => ("\\eta", Ord), 'θ' => ("\\theta", Ord), 'ϑ' => ("\\vartheta", Ord), 'ι' => ("\\iota", Ord), 'κ' => ("\\kappa", Ord), 'λ' => ("\\lambda", Ord),
        '\u{b5}' | '\u{3bc}' => ("\\mu", Ord), 'ν' => ("\\nu", Ord), 'ξ' => ("\\xi", Ord), 'π' => ("\\pi", Ord), 'ϖ' => ("\\varpi", Ord), 'ρ' => ("\\rho", Ord), 'ϱ' => ("\\varrho", Ord), 'σ' => ("\\sigma", Ord),
        'ς' => ("\\varsigma", Ord), 'τ' => ("\\tau", Ord), 'υ' => ("\\upsilon", Ord), 'ϕ' => ("\\phi", Ord), 'φ' => ("\\varphi", Ord), 'χ' => ("\\chi", Ord), 'ψ' => ("\\psi", Ord), 'ω' => ("\\omega", Ord),
        'Γ' => ("\\Gamma", Ord), '\u{2206}' | '\u{394}' => ("\\Delta", Ord), 'Θ' => ("\\Theta", Ord), 'Λ' => ("\\Lambda", Ord), 'Ξ' => ("\\Xi", Ord), 'Π' => ("\\Pi", Ord), 'Σ' => ("\\Sigma", Ord), 'Υ' => ("\\Upsilon", Ord),
        'Φ' => ("\\Phi", Ord), 'Ψ' => ("\\Psi", Ord), '\u{3a9}' | '\u{2126}' => ("\\Omega", Ord),
        '−' => ("-", Ord), '×' => ("\\times", Ord), '·' | '\u{22c5}' => ("\\cdot", Ord), '∗' => ("*", Ord), '±' => ("\\pm", Ord), '∓' => ("\\mp", Ord), '÷' => ("\\div", Ord), '◦' | '∘' => ("\\circ", Ord), '•' => ("\\bullet", Ord),
        '⊗' => ("\\otimes", Ord), '⊕' => ("\\oplus", Ord), '⊙' => ("\\odot", Ord), '⊖' => ("\\ominus", Ord), '⊛' => ("\\circledast", Ord), '⊠' => ("\\boxtimes", Ord), '⊞' => ("\\boxplus", Ord), '∩' => ("\\cap", Ord), '∪' => ("\\cup", Ord), '⊔' => ("\\sqcup", Ord), '⊓' => ("\\sqcap", Ord), '⊎' => ("\\uplus", Ord),
        '∧' => ("\\wedge", Ord), '∨' => ("\\vee", Ord), '⋆' => ("\\star", Ord), '†' => ("\\dagger", Ord), '‡' => ("\\ddagger", Ord), '≀' => ("\\wr", Ord), '⋉' => ("\\ltimes", Ord), '⋊' => ("\\rtimes", Ord),
        '∈' => ("\\in", Ord), '∉' => ("\\notin", Ord), '∋' => ("\\ni", Ord), '⊂' => ("\\subset", Ord), '⊃' => ("\\supset", Ord), '⊆' => ("\\subseteq", Ord), '⊇' => ("\\supseteq", Ord), '⊊' => ("\\subsetneq", Ord), '⊋' => ("\\supsetneq", Ord), '⊑' => ("\\sqsubseteq", Ord), '⊒' => ("\\sqsupseteq", Ord),
        '≤' => ("\\le", Ord), '≥' => ("\\ge", Ord), '⩽' => ("\\leqslant", Ord), '⩾' => ("\\geqslant", Ord), '≪' => ("\\ll", Ord), '≫' => ("\\gg", Ord), '≠' => ("\\ne", Ord), '≡' => ("\\equiv", Ord), '∼' => ("\\sim", Ord), '≃' => ("\\simeq", Ord), '≈' => ("\\approx", Ord), '≅' => ("\\cong", Ord), '≍' => ("\\asymp", Ord), '∝' => ("\\propto", Ord), '≲' => ("\\lesssim", Ord), '≳' => ("\\gtrsim", Ord),
        '≺' => ("\\prec", Ord), '≻' => ("\\succ", Ord), '⪯' => ("\\preceq", Ord), '⪰' => ("\\succeq", Ord), '≼' => ("\\preccurlyeq", Ord), '≽' => ("\\succcurlyeq", Ord), '⊢' => ("\\vdash", Ord), '⊣' => ("\\dashv", Ord), '⊨' => ("\\models", Ord), '⊥' => ("\\perp", Ord), '⊤' => ("\\top", Ord), '∥' | '‖' => ("\\|", Ord), '∣' => ("|", Ord), '∤' => ("\\nmid", Ord), '⋈' => ("\\bowtie", Ord), '≜' => ("\\triangleq", Ord), '≔' => (":=", Ord),
        '→' => ("\\to", Ord), '←' => ("\\leftarrow", Ord), '↔' => ("\\leftrightarrow", Ord), '⇒' => ("\\Rightarrow", Ord), '⇐' => ("\\Leftarrow", Ord), '⇔' => ("\\Leftrightarrow", Ord), '↦' => ("\\mapsto", Ord), '↪' => ("\\hookrightarrow", Ord), '↠' => ("\\twoheadrightarrow", Ord), '⟶' => ("\\longrightarrow", Ord), '⟹' => ("\\Longrightarrow", Ord), '⟺' => ("\\iff", Ord), '⟼' => ("\\longmapsto", Ord), '⇀' => ("\\rightharpoonup", Ord), '⇝' => ("\\rightsquigarrow", Ord), '⊸' => ("\\multimap", Ord),
        '↑' => ("\\uparrow", Ord), '↓' => ("\\downarrow", Ord), '⇑' => ("\\Uparrow", Ord), '⇓' => ("\\Downarrow", Ord), '↗' => ("\\nearrow", Ord), '↘' => ("\\searrow", Ord), '↾' => ("\\upharpoonright", Ord),
        '∞' => ("\\infty", Ord), '∂' => ("\\partial", Ord), '∇' => ("\\nabla", Ord), '∀' => ("\\forall", Ord), '∃' => ("\\exists", Ord), '∅' => ("\\emptyset", Ord), '¬' => ("\\neg", Ord), 'ℓ' => ("\\ell", Ord), 'ℏ' => ("\\hbar", Ord), 'ℜ' => ("\\Re", Ord), 'ℑ' => ("\\Im", Ord), 'ℵ' => ("\\aleph", Ord), '℘' => ("\\wp", Ord), 'ı' => ("\\imath", Ord), 'ȷ' => ("\\jmath", Ord), '♯' => ("\\sharp", Ord), '♭' => ("\\flat", Ord), '♮' => ("\\natural", Ord), '□' => ("\\square", Ord), '■' => ("\\blacksquare", Ord), '△' => ("\\triangle", Ord), '▽' => ("\\triangledown", Ord), '⊳' => ("\\rhd", Ord), '⊲' => ("\\lhd", Ord), '♢' | '⋄' => ("\\diamond", Ord), '∠' => ("\\angle", Ord), '…' => ("\\ldots", Ord), '⋯' => ("\\cdots", Ord), '⋮' => ("\\vdots", Ord), '⋱' => ("\\ddots", Ord), '§' => ("\\S", Ord),
        '′' => ("\\prime", Ord), '%' => ("\\%", Ord), '#' => ("\\#", Ord), '&' => ("\\&", Ord), '$' => ("\\$", Ord), '_' => ("\\_", Ord), '\\' | '∖' => ("\\setminus", Ord),
        '∑' => ("\\sum", Op), '∏' => ("\\prod", Op), '∐' => ("\\coprod", Op), '∫' => ("\\int", Op), '∬' => ("\\iint", Op), '∮' => ("\\oint", Op), '⋃' => ("\\bigcup", Op), '⋂' => ("\\bigcap", Op), '⨁' => ("\\bigoplus", Op), '⨂' => ("\\bigotimes", Op), '⋁' => ("\\bigvee", Op), '⋀' => ("\\bigwedge", Op), '⨆' => ("\\bigsqcup", Op),
        '(' => ("(", Open), '[' => ("[", Open), '{' => ("\\{", Open), '⟨' | '〈' => ("\\langle", Open), '⌊' => ("\\lfloor", Open), '⌈' => ("\\lceil", Open),
        ')' => (")", Close), ']' => ("]", Close), '}' => ("\\}", Close), '⟩' | '〉' => ("\\rangle", Close), '⌋' => ("\\rfloor", Close), '⌉' => ("\\rceil", Close),
        '\u{2c6}' | '\u{302}' => ("\\hat", Accent), '\u{2dc}' | '\u{303}' => ("\\tilde", Accent), '\u{af}' | '\u{2c9}' | '\u{304}' => ("\\bar", Accent), '\u{2d9}' | '\u{307}' => ("\\dot", Accent), '\u{a8}' | '\u{308}' => ("\\ddot", Accent), '\u{20d7}' => ("\\vec", Accent), '\u{2c7}' => ("\\check", Accent), '\u{2d8}' => ("\\breve", Accent), '\u{b4}' => ("\\acute", Accent),
        _ => return None,
    })
}
/// TeX's big-symbol font has no Unicode names, so PDFium returns raw codes. Last value: part of a stacked bracket.
fn ex(c: char) -> Option<(&'static str, K, bool)> {
    use K::*;
    let b = |i: usize| ["(", ")", "[", "]", "\\lfloor", "\\rfloor", "\\lceil", "\\rceil", "\\{", "\\}", "\\langle", "\\rangle", "|", "\\|", "/", "\\backslash"][i];
    let u = c as usize;
    let k = |i: usize| if i >= 12 { Ord } else if i % 2 == 0 { Open } else { Close };
    Some(match u {
        0..=11 => (b(u), k(u), false), 14 | 15 => (b(u), Ord, false), 12 | 13 => (b(u), Ord, true),
        0x10 | 0x11 => (b(u - 0x10), k(u - 0x10), false), 0x12..=0x1d => (b(u - 0x12), k(u - 0x12), false), 0x20..=0x2b => (b(u - 0x20), k(u - 0x20), false),
        0x1e | 0x2c | 0x2e => ("/", Ord, false), 0x1f | 0x2d | 0x2f => ("\\backslash", Ord, false),
        0x30 | 0x40 | 0x42 | 0xf8eb..=0xf8ed => ("(", Open, true), 0x31 | 0x41 | 0x43 | 0xf8f6..=0xf8f8 => (")", Close, true),
        0x32 | 0x34 | 0x36 | 0xf8ee..=0xf8f0 => ("[", Open, true), 0x33 | 0x35 | 0x37 | 0xf8f9..=0xf8fb => ("]", Close, true),
        0x38 | 0x3a | 0x3c | 0x3e | 0xf8f1..=0xf8f4 => ("\\{", Open, true), 0x39 | 0x3b | 0x3d | 0xf8fc..=0xf8fe => ("\\}", Close, true),
        0x44 => ("\\langle", Open, false), 0x45 => ("\\rangle", Close, false), 0x68..=0x6f => { let i = u - 0x68; (b(i + 2), k(i), false) }
        0x46 | 0x47 => ("\\bigsqcup", Op, false), 0x48 | 0x49 => ("\\oint", Op, false), 0x4a | 0x4b => ("\\bigodot", Op, false), 0x4c | 0x4d => ("\\bigoplus", Op, false), 0x4e | 0x4f => ("\\bigotimes", Op, false),
        0x50 | 0x58 => ("\\sum", Op, false), 0x51 | 0x59 => ("\\prod", Op, false), 0x52 | 0x5a => ("\\int", Op, false), 0x53 | 0x5b => ("\\bigcup", Op, false), 0x54 | 0x5c => ("\\bigcap", Op, false), 0x55 | 0x5d => ("\\biguplus", Op, false), 0x56 | 0x5e => ("\\bigwedge", Op, false), 0x57 | 0x5f => ("\\bigvee", Op, false), 0x60 | 0x61 => ("\\coprod", Op, false),
        0x62..=0x64 => ("\\widehat", Wide, false), 0x65..=0x67 => ("\\widetilde", Wide, false), 0x70..=0x74 => ("\\sqrt", Ord, false),
        0x2c6 | 0xb4 => ("\\int", Op, false), 0xd5 | 0xcd => ("\\sum", Op, false),
        _ => return sym(c).map(|(a, b)| (a, b, false)),
    })
}
/// The mathabx fonts reuse text codes for symbols.
fn abx(c: char) -> char {
    match c { 'p' => '(', 'q' => ')', 'r' => '[', 's' => ']', 't' => '{', 'u' => '}', 'x' => '⟨', 'y' => '⟩', '`' => '+', '´' => '−', '“' => '=', 'P' => '∈', 'X' => '∩', 'Y' => '∪', '}' => '‖', '|' => '|', '¨' => '·', 'ˆ' => '×', '˚' => '∗', 'ď' => '≤', 'ě' => '≥', 'ă' => '<', 'ą' => '>', 'Ñ' => '→', 'Ð' => '←', 'ã' => ',', '‹' => '⋆', 'À' => '≲', 'Á' => '≳', '8' => '∞', 'b' => '⊗', '‘' => '⊕', 'Ă' => '⊂', 'Ď' => '⊆', '„' => '∼', '”' => '≡', '«' => '≈', '\u{2030}' => '↦', '˝' => '∘', '˘' => '±', '@' => '∀', 'D' => '∃', 'R' => '∉', 'z' => '\\', '{' => '/', '1' => '′', _ => c }
}
/// Symbols PDFium could not name come back as raw codes of TeX's symbol font.
fn cmsy(c: char) -> char {
    match c { 'a' => '⊣', 'b' => '⌊', 'c' => '⌋', 'd' => '⌈', 'e' => '⌉', 'f' => '{', 'g' => '}', 'h' => '⟨', 'i' => '⟩', 'j' => '|', 'k' => '‖', 'n' => '\\', 'o' => '≀', 'p' => '√', 'q' => '∐', 'r' => '∇', 's' => '∫', 't' => '⊔', 'u' => '⊓', 'v' => '⊑', 'w' => '⊒', 'x' => '§', 'y' => '†', 'z' => '‡',
        '\0' => '−', '\u{1}' => '·', '\u{2}' => '×', '\u{3}' => '∗', '\u{6}' => '±', '\u{8}' => '⊕', '\u{e}' => '◦', '\u{f}' => '•', '\u{11}' => '≡', '\u{12}' => '⊆', '\u{14}' => '≤', '\u{15}' => '≥', '\u{18}' => '∼', '\u{19}' => '≈', '\u{1a}' => '⊂', '!' => '→', '1' => '∞', '2' => '∈', '8' => '∀', '9' => '∃', '0' => '′', ';' => '∅', 'ˆ' | '^' => '∧', '_' => '∨', '[' => '∪', '\'' => '≃', ')' => '⇒', '$' => '↔', '5' => '△', ':' => '¬', '?' => '⊥', '>' => '⊤', _ => c }
}
const NAMES: [&str; 40] = ["log", "ln", "exp", "sin", "cos", "tan", "cot", "sec", "csc", "sinh", "cosh", "tanh", "arcsin", "arccos", "arctan", "lim", "limsup", "liminf", "sup", "inf", "max", "min", "det", "dim", "ker", "deg", "arg", "gcd", "Pr", "hom", "mod", "Hom", "Aut", "End", "Ext", "Tor", "Tr", "tr", "rank", "argmin"];
const BUILTIN: usize = 30;
const LIMITS: [&str; 10] = ["\\lim", "\\sup", "\\inf", "\\max", "\\min", "\\det", "\\gcd", "\\Pr", "\\limsup", "\\liminf"];

fn glyph(c: &Ch) -> Option<G> {
    if c.size <= 0. { return None; }
    let mut g = G { s: String::new(), k: K::Ord, r: c.ink, size: c.size, oy: c.oy, tall: false, roman: false, style: "" };
    let ch = if c.f == F::Abx { abx(c.c) } else { c.c };
    if c.f == F::AbxEx { if let Some((x, k)) = match c.c { 'ř' | 'ÿ' => Some(("\\sum", K::Op)), '˜' => Some(("(", K::Open)), '¸' => Some((")", K::Close)), _ => None } { g.s = x.into(); g.k = k; g.oy = f32::NAN; return Some(g); }
        if !"$%&".contains(c.c) { return None; } g.s = "\\{".into(); g.k = K::Open; g.tall = true; g.oy = f32::NAN; return Some(g); }
    if c.f == F::Ex { let (s, k, t) = ex(c.c)?; g.s = s.into(); g.k = k; g.tall = t; g.oy = f32::NAN; if s == "\\widehat" || s == "\\widetilde" { g.oy = c.oy; } return Some(g); }
    let ch = if c.cm { cmsy(ch) } else { ch };
    // the two phi shapes are often swapped in the text layer, but only one of them is tall
    let ch = if matches!(ch, 'φ' | 'ϕ') && c.f != F::Text { if c.oy - c.ink.y0 > 0.58 * c.size { 'ϕ' } else { 'φ' } } else { ch };
    let (ch, st) = plain(ch).unwrap_or((ch, ""));
    if st != "" { g.style = st; }
    if let Some((s, k)) = sym(ch) {
        if c.f != F::Text || !matches!(k, K::Accent) || c.c != '\u{b4}' { g.s = s.into(); g.k = k; }
        if c.bold && c.f == F::Math && ch.is_alphabetic() { g.style = "\\boldsymbol"; }
        return Some(g);
    }
    match ch { 'ℝ' | 'ℂ' | 'ℕ' | 'ℤ' | 'ℚ' | 'ℙ' => { g.s = match ch { 'ℝ' => "R", 'ℂ' => "C", 'ℕ' => "N", 'ℤ' => "Z", 'ℚ' => "Q", _ => "P" }.into(); g.style = "\\mathbb"; return Some(g); } _ => {} }
    if ch == '\u{338}' || (c.f == F::Cal && ch == '6') { g.s = "\\not".into(); return Some(g); }
    if c.stm { match ch { 'J' => { g.s = "\\llbracket".into(); return Some(g); } 'K' => { g.s = "\\rrbracket".into(); return Some(g); } _ => {} } }
    if c.f == F::Cal && ch == '7' { g.s = "\\mapstochar".into(); return Some(g); }
    if ch == '√' { g.s = "\\sqrt".into(); return Some(g); }
    if (ch as u32) < 32 || (0xe000..0xf900).contains(&(ch as u32)) || ch == '\u{fffd}' { return None; }
    if ch.is_alphabetic() {
        match c.f { F::Bb => g.style = "\\mathbb", F::Cal => g.style = "\\mathcal", F::Frak => g.style = "\\mathfrak", F::Text => g.roman = true, _ => {} }
        if c.bold && g.style.is_empty() && !g.roman { g.style = "\\boldsymbol"; }
        match ch { '\u{fb00}' => g.s = "ff".into(), '\u{fb01}' => g.s = "fi".into(), '\u{fb02}' => g.s = "fl".into(), '\u{fb03}' => g.s = "ffi".into(), _ => g.s.push(ch) }
        return Some(g);
    }
    g.s = match ch { '–' | '-' | '\u{ad}' => "-".into(), '’' => "'".into(), _ => ch.to_string() };
    Some(g)
}
fn bounds(g: &[G]) -> Rect { g.iter().skip(1).fold(g[0].r, |a, b| a.union(&b.r)) }

/// Stacked bracket pieces that share a column become one bracket.
fn brackets(gs: Vec<G>) -> Vec<G> {
    let mut o: Vec<G> = vec![];
    for g in gs {
        if g.tall && let Some(p) = o.iter_mut().find(|p| p.tall && p.s == g.s && (p.r.cx() - g.r.cx()).abs() < 0.45 * g.size && g.r.y0 < p.r.y1 + 0.6 * g.size && g.r.y1 > p.r.y0 - 0.6 * g.size) { p.r = p.r.union(&g.r); continue; }
        o.push(g);
    }
    o
}
/// Fraction bars, roots and overlines, innermost first.
fn bars(mut gs: Vec<G>, rules: &[Rect]) -> Vec<G> {
    let mut rs: Vec<Rect> = rules.to_vec();
    rs.sort_by(|a, b| a.w().total_cmp(&b.w()));
    for (i, r) in rs.iter().enumerate() {
        let em = gs.iter().map(|g| g.size).fold(0., f32::max);
        let inside = |g: &G| g.r.cx() > r.x0 - 1. && g.r.cx() < r.x1 + 1. && g.r.w() < r.w() + 0.8 * em;
        let blocked = |g: &G| rs.iter().enumerate().any(|(j, q)| j != i && !(q.cy() >= g.r.y0 - 0.5 && q.cy() <= g.r.y1 + 0.5) && q.x0 < g.r.cx() && q.x1 > g.r.cx() && (q.cy() - r.cy()) * (q.cy() - g.r.cy()) < 0. && (q.cy() - r.cy()).abs() > 0.5);
        // follow touching rows of symbols away from the bar
        let side = |up: bool| -> Vec<usize> {
            let mut c: Vec<(f32, f32, usize)> = gs.iter().enumerate().filter(|(_, g)| inside(g) && !blocked(g) && (g.r.cy() < r.cy()) == up).map(|(k, g)| if up { (r.y0 - g.r.y1, r.y0 - g.r.y0, k) } else { (g.r.y0 - r.y1, g.r.y1 - r.y1, k) }).collect();
            c.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut end, mut v): (f32, Vec<usize>) = (0., vec![]);
            for (a, b, k) in c {
                let g = &gs[k];
                if a > end + if v.is_empty() { 0.8 * em } else { 0.45 * g.size.min(em) } { break; }
                if v.iter().any(|&q| !matches!(gs[q].k, K::Accent | K::Wide)) && a > end + 0.04 * em && (g.k == K::Frac || g.size > 0.88 * gs[v[0]].size) { break; }
                let owned = a > 0.6 * em && rs.iter().enumerate().any(|(j, q)| j != i && q.x0 < g.r.cx() && q.x1 > g.r.cx() && if up { q.y1 < g.r.y0 && g.r.y0 - q.y1 < 0.35 * em } else { q.y0 > g.r.y1 && q.y0 - g.r.y1 < 0.35 * em });
                if owned { break; }
                end = end.max(b); v.push(k);
            }
            if v.len() > 1 {
                let top = v.iter().copied().filter(|&k| gs[k].oy.is_finite()).max_by(|&a, &b| gs[a].size.total_cmp(&gs[b].size));
                if let Some(z) = top.map(|k| gs[k].size) {
                    let x = v.iter().copied().min_by(|&a, &b| gs[a].r.x0.total_cmp(&gs[b].r.x0)).unwrap();
                    let (g, others) = (&gs[x], v.iter().copied().filter(|&k| k != x).collect::<Vec<_>>());
                    let same = others.iter().filter(|&&k| gs[k].size > 0.88 * z && (gs[k].oy - g.oy).abs() < 0.15 * z).count();
                    let big = others.iter().filter(|&&k| gs[k].size > 0.88 * z).count();
                    if g.oy.is_finite() && g.k == K::Ord && g.size > 0.6 * z && same == 0 && big > 0 && g.r.x0 < r.x0 + 0.05 * em && others.iter().all(|&k| gs[k].r.x0 > g.r.x1 - 0.1 * em || gs[k].r.x0 > g.r.cx()) && others.iter().any(|&k| (gs[k].oy - g.oy).abs() > 0.15 * z) && !up { v = others; }
                }
            }
            v
        };
        let root = gs.iter().position(|g| g.s == "\\sqrt" && (g.r.x1 - r.x0).abs() < 0.35 * em && r.cy() > g.r.y0 - 0.4 * em && r.cy() < g.r.y0 + 0.4 * em);
        let (up, dn) = (side(true), side(false));
        let near = |v: &[usize], up: bool| v.iter().map(|&k| if up { r.y0 - gs[k].r.y1 } else { gs[k].r.y0 - r.y1 }).fold(f32::MAX, f32::min);
        let take = |v: &[usize]| -> Vec<G> { v.iter().map(|&k| gs[k].clone()).collect() };
        let (s, used, k) = if let Some(q) = root {
            let dn: Vec<usize> = dn.into_iter().filter(|&k| k != q && gs[k].r.y0 < gs[q].r.y1).collect();
            if dn.is_empty() { continue; }
            let mut u = dn.clone(); u.push(q);
            (format!("\\sqrt{{{}}}", row(take(&dn), 0)), u, K::Ord)
        } else if !up.is_empty() && !dn.is_empty() {
            // an overline sits right on its symbols; a fraction bar covers both sides evenly
            let span = |v: &[usize]| { let b = bounds(&take(v)); b.w() / r.w() };
            if near(&up, true) > 0.55 * em || span(&up).max(span(&dn)) < 0.45 { (format!("\\overline{{{}}}", row(take(&dn), 0)), dn, K::Ord) }
            else { let mut u = up.clone(); u.extend(&dn); (format!("\\frac{{{}}}{{{}}}", rows(take(&up)), rows(take(&dn))), u, K::Frac) }
        } else if !dn.is_empty() && near(&dn, false) < 0.4 * em { (format!("\\overline{{{}}}", row(take(&dn), 0)), dn, K::Ord) }
        else if !up.is_empty() && near(&up, true) < 0.4 * em { (format!("\\underline{{{}}}", row(take(&up), 0)), up, K::Ord) } else { continue };
        let part = take(&used);
        let size = part.iter().map(|g| g.size).fold(0., f32::max);
        let first = part.iter().filter(|g| g.size > 0.9 * size && g.oy.is_finite() && g.s != "\\sqrt" && g.k != K::Frac).min_by(|a, b| a.r.x0.total_cmp(&b.r.x0)).map(|g| g.oy).or_else(|| part.iter().find(|g| g.k == K::Frac).map(|g| g.oy + 0.25 * size)).unwrap_or(f32::NAN);
        let oy = if k == K::Frac { r.cy() } else { first };
        let mut b = bounds(&part); b = b.union(r);
        let mut n = 0; gs.retain(|_| { n += 1; !used.contains(&(n - 1)) });
        gs.push(G { s, k, r: b, size, oy, tall: false, roman: false, style: "" });
    }
    gs
}
fn accents(mut gs: Vec<G>) -> Vec<G> {
    while let Some(i) = gs.iter().position(|g| matches!(g.k, K::Accent | K::Wide)) {
        let a = gs.remove(i);
        let hit: Vec<usize> = if a.k == K::Wide {
            gs.iter().enumerate().filter(|(_, g)| g.r.cx() > a.r.x0 - 0.1 * a.size && g.r.cx() < a.r.x1 + 0.1 * a.size && g.r.cy() > a.r.y0 && g.r.y0 < a.r.y1 + a.size * 0.8).map(|x| x.0).collect()
        } else {
            gs.iter().enumerate().filter(|(_, g)| g.k == K::Ord && g.r.cy() > a.r.cy() && g.r.y0 < a.r.y1 + 0.5 * a.size && (g.r.cx() - a.r.cx()).abs() < 0.5 * g.r.w().max(0.4 * a.size) + 0.15 * a.size).min_by(|x, y| (x.1.r.cx() - a.r.cx()).abs().total_cmp(&(y.1.r.cx() - a.r.cx()).abs())).map(|x| vec![x.0]).unwrap_or_default()
        };
        if hit.is_empty() { continue; }
        let part: Vec<G> = hit.iter().map(|&k| gs[k].clone()).collect();
        let g0 = part[0].clone();
        let inner = row(part.clone(), 0);
        let mut n = 0; gs.retain(|_| { n += 1; !hit.contains(&(n - 1)) });
        gs.push(G { s: format!("{}{{{}}}", a.s, inner), k: K::Ord, r: bounds(&part).union(&a.r), size: g0.size, oy: g0.oy, tall: false, roman: false, style: "" });
    }
    gs
}
/// Neighbouring upright letters become an operator name or a word.
fn names(gs: Vec<G>) -> Vec<G> {
    let mut o: Vec<G> = vec![];
    let mut used = vec![false; gs.len()];
    for i in 0..gs.len() {
        if used[i] { continue; }
        let mut v = vec![i];
        if gs[i].roman {
            for j in i + 1..gs.len() {
                let (g, p) = (&gs[j], &gs[*v.last().unwrap()]);
                if g.r.x0 - p.r.x1 > 0.4 * p.size { break; }
                let same = !used[j] && (g.oy - p.oy).abs() < 0.1 * p.size && (g.size / p.size - 1.).abs() < 0.1;
                if same && g.roman && g.r.x0 - p.r.x1 < if p.size < 18. { 0.36 } else { 0.28 } * p.size { v.push(j); } else if same { break; }
            }
        }
        if v.len() < 2 { o.push(gs[i].clone()); continue; }
        let part: Vec<G> = v.iter().map(|&k| gs[k].clone()).collect();
        for k in v { used[k] = true; }
        let w: String = part.iter().map(|g| g.s.as_str()).collect();
        let s = match NAMES.iter().position(|n| *n == w) { Some(k) if k < BUILTIN => format!("\\{w}"), Some(_) => format!("\\operatorname{{{w}}}"), None => format!("\\text{{{w}}}") };
        o.push(G { s, k: K::Name, r: bounds(&part), size: part[0].size, oy: part[0].oy, tall: false, roman: false, style: "" });
    }
    o
}
/// \not is printed over the sign it negates.
fn nots(mut gs: Vec<G>) -> Vec<G> {
    while let Some(i) = gs.iter().position(|g| g.s == "\\not") {
        let n = gs.remove(i);
        if let Some(g) = gs.iter_mut().filter(|g| (g.r.cx() - n.r.cx()).abs() < 0.35 * n.size && (g.r.cy() - n.r.cy()).abs() < 0.4 * n.size).min_by(|a, b| (a.r.cx() - n.r.cx()).abs().total_cmp(&(b.r.cx() - n.r.cx()).abs())) {
            g.s = match g.s.as_str() { "=" => "\\ne".into(), "\\in" => "\\notin".into(), x => format!("\\not{x}") };
        }
    }
    gs
}
fn push(o: &mut String, s: &str) {
    let mut e = o.chars().rev().take_while(|c| c.is_ascii_alphabetic());
    let cmd = e.next().is_some() && { let n = o.chars().rev().take_while(|c| c.is_ascii_alphabetic()).count(); o[..o.len() - n].ends_with('\\') };
    if cmd && s.starts_with(|c: char| c.is_ascii_alphabetic()) { o.push(' '); }
    o.push_str(s);
}
/// One line of math: base symbols on the baseline, everything else is a script of its neighbour.
fn row(gs: Vec<G>, depth: usize) -> String {
    if gs.is_empty() || depth > 6 { return String::new(); }
    let mut gs = accents(gs);
    if gs.is_empty() { return String::new(); }
    gs.sort_by(|a, b| a.r.x0.total_cmp(&b.r.x0));
    let mut gs = names(nots(gs));
    if let Some(i) = gs.iter().position(|g| g.s == "=" && gs.iter().any(|t| t.s == "\\sim" && (t.r.cx() - g.r.cx()).abs() < 0.12 * g.size && t.r.cy() < g.r.cy())) { let c = gs[i].r.cx(); gs[i].s = "\\cong".into(); let z = gs[i].size; gs.retain(|t| !(t.s == "\\sim" && (t.r.cx() - c).abs() < 0.12 * z)); }
    let sized: Vec<&G> = gs.iter().filter(|g| g.oy.is_finite() && g.k != K::Frac && g.s != "\\prime").collect();
    let em = if sized.is_empty() { gs.iter().map(|g| g.size).fold(0., f32::max) } else { sized.iter().map(|g| g.size).fold(0., f32::max) };
    // most common baseline among full-size symbols
    let full: Vec<&&G> = sized.iter().filter(|g| g.size > 0.88 * em).collect();
    let base = full.iter().map(|g| (full.iter().filter(|h| (h.oy - g.oy).abs() < 0.08 * em).count(), g.oy)).fold((0, f32::NAN), |a, b| if b.0 > a.0 { b } else { a }).1;
    let base = if base.is_nan() { gs.iter().filter(|g| g.k == K::Frac).map(|g| g.oy + 0.25 * em).next().unwrap_or_else(|| gs[0].r.y1) } else { base };
    let on = |g: &G| if g.oy.is_nan() { g.r.y0 < base && g.r.y1 > base - 0.5 * em } else if g.k == K::Frac { (g.oy + 0.25 * em - base).abs() < 0.13 * em } else { g.s != "\\prime" && g.size > 0.88 * em && (g.oy - base).abs() < 0.2 * em };
    let main: Vec<usize> = (0..gs.len()).filter(|&i| on(&gs[i])).collect();
    if main.is_empty() { let mut o = String::new(); for g in &gs { push(&mut o, &g.s); } return o; }
    let (mut up, mut dn): (Vec<Vec<G>>, Vec<Vec<G>>) = (vec![vec![]; main.len() + 1], vec![vec![]; main.len() + 1]);
    let small: Vec<usize> = (0..gs.len()).filter(|&i| !on(&gs[i])).collect();
    let mid = |g: &G| if g.oy.is_nan() || g.k == K::Frac { g.r.cy() + 0.25 * g.size } else { g.oy };
    // scripts above or below a big operator are its limits
    let mut left = vec![];
    let mut k = 0;
    while k < small.len() {
        let g = &gs[small[k]];
        let above = mid(g) < base - 0.05 * em;
        let mut e = k + 1;
        let mut b = g.r;
        let ops: Vec<f32> = main.iter().filter(|m| gs[**m].k == K::Op || LIMITS.contains(&gs[**m].s.as_str())).map(|m| gs[*m].r.cx()).collect();
        let near = |x: f32| ops.iter().copied().min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()));
        while e < small.len() && !(gs[small[e]].r.x0 - b.x1 > 0.08 * em && near(gs[small[e]].r.cx()) != near(b.cx())) && (mid(&gs[small[e]]) < base - 0.05 * em) == above && gs[small[e]].r.x0 - b.x1 < 0.5 * em { b = b.union(&gs[small[e]].r); e += 1; }
        let op = main.iter().enumerate().filter(|(_, m)| { let o = &gs[**m]; (o.k == K::Op || LIMITS.contains(&o.s.as_str())) && b.x0 < o.r.x1 - 0.2 * o.r.w() && b.x1 > o.r.x0 && if above { b.cy() < o.r.y0 + 0.1 * em } else { b.cy() > o.r.y1 - 0.1 * em } }).min_by(|x, y| (gs[*x.1].r.cx() - b.cx()).abs().total_cmp(&(gs[*y.1].r.cx() - b.cx()).abs())).map(|x| x.0);
        match op { Some(i) => { let t = if above { &mut up } else { &mut dn }; t[i + 1].extend(small[k..e].iter().map(|&j| gs[j].clone())); } None => left.extend(small[k..e].iter().copied()) }
        k = e;
    }
    for j in left {
        let g = &gs[j];
        let i = main.iter().filter(|&&m| gs[m].r.x0 <= g.r.x0 + 0.02 * em).count();
        // a smaller symbol right after a script is a script of that script
        let lead = |v: &Vec<G>| v.iter().filter(|p| g.size < 0.88 * p.size && p.r.x0 < g.r.x0).map(|p| (g.r.x0 - p.r.x1).abs() / em + 1.5 * (mid(p) - mid(g)).abs() / em).fold(f32::MAX, f32::min);
        let (u, d) = (lead(&up[i]), lead(&dn[i]));
        let a = if u < 1.2 || d < 1.2 { u < d } else { mid(g) < base - 0.02 * em };
        if a { up[i].push(g.clone()) } else { dn[i].push(g.clone()) }
    }
    // tall brackets become \left ... \right when they pair up
    let mut pair = vec![0i8; main.len()];
    let mut st: Vec<usize> = vec![];
    for (n, &m) in main.iter().enumerate() {
        let g = &gs[m];
        if g.r.h() < 1.25 * em && !g.tall { continue; }
        if g.k == K::Open { st.push(n) } else if g.k == K::Close && let Some(p) = st.pop() { pair[p] = 1; pair[n] = -1; }
    }
    let mut o = String::new();
    let scripts = |o: &mut String, i: usize| {
        for (v, c) in [(&dn[i], '_'), (&up[i], '^')] {
            if v.is_empty() { continue; }
            let s = row(v.clone(), depth + 1);
            if !s.is_empty() { o.push(c); o.push('{'); o.push_str(&s); o.push('}'); }
        }
    };
    if !up[0].is_empty() || !dn[0].is_empty() { o.push_str("{}"); scripts(&mut o, 0); }
    let mut n = 0;
    while n < main.len() {
        let g = &gs[main[n]];
        let nx = main.get(n + 1).map(|&m| &gs[m]);
        let bare = |i: usize| up[i].is_empty() && dn[i].is_empty();
        if g.s == "9" && nx.is_some_and(|x| x.s == "9") && main.get(n + 2).is_some_and(|&m| gs[m].s == "K") { push(&mut o, "\\dashrightarrow"); scripts(&mut o, n + 3); n += 3; continue; }
        if g.s == "\\mapstochar" { if main.get(n + 2).is_some_and(|&m| gs[m].s == "\\to") && nx.unwrap().s == "-" { push(&mut o, "\\longmapsto"); scripts(&mut o, n + 3); n += 3; continue; } n += 1; if let Some(x) = nx && x.s == "\\to" { push(&mut o, if x.r.w() > 1.2 * em { "\\longmapsto" } else { "\\mapsto" }); scripts(&mut o, n + 1); n += 1; } continue; }
        if bare(n + 1) && let Some(x) = nx && g.r.x1 > x.r.x0 - 0.02 * em {
            let l = match (g.s.as_str(), x.s.as_str()) { ("-", "\\to") => "\\longrightarrow", ("\\leftarrow", "-") => "\\longleftarrow", ("=", "\\Rightarrow") => "\\Longrightarrow", ("\\Leftarrow", "=") => "\\Longleftarrow", ("\\Leftarrow", "\\Rightarrow") => "\\iff", ("\\leftarrow", "\\to") => "\\longleftrightarrow", _ => "" };
            if !l.is_empty() { push(&mut o, l); scripts(&mut o, n + 2); n += 2; continue; }
        }
        // three dots
        if (g.s == "." || g.s == "\\cdot") && n + 2 < main.len() && gs[main[n + 1]].s == g.s && gs[main[n + 2]].s == g.s && bare(n + 1) && bare(n + 2) { push(&mut o, if g.s == "." && gs[main[n + 1]].r.x0 - g.r.x1 < 0.22 * em && !(n > 0 && gs[main[n - 1]].s == ",") { "..." } else if g.s == "." { "\\ldots" } else { "\\cdots" }); scripts(&mut o, n + 3); n += 3; continue; }
        if g.s == "," && let Some(x) = nx && x.s == "\\to" && g.r.x1 > x.r.x0 - 0.1 * em { push(&mut o, "\\hookrightarrow"); scripts(&mut o, n + 2); n += 2; continue; }
        // a run of letters in one style shares one command
        if !g.style.is_empty() && g.s.chars().all(|c| c.is_ascii_alphabetic()) || g.style == "\\boldsymbol" {
            let mut e = n; let mut t = g.s.clone();
            while bare(e + 1) && e + 1 < main.len() && gs[main[e + 1]].style == g.style && gs[main[e + 1]].r.x0 - gs[main[e]].r.x1 < 0.3 * em { e += 1; push(&mut t, &gs[main[e]].s); }
            push(&mut o, &format!("{}{{{t}}}", g.style)); scripts(&mut o, e + 1); n = e + 1; continue;
        }
        if g.s == "\\lim" && dn[n + 1].len() > 0 && dn[n + 1].iter().all(|x| ["-", "\\to"].contains(&x.s.as_str())) && dn[n + 1].iter().any(|x| x.s == "\\to") { push(&mut o, "\\varinjlim"); n += 1; continue; }
        if g.k == K::Name && g.s.starts_with("\\text") {
            let sp = |a: &G, b: &G| b.r.x0 - a.r.x1 > 0.2 * em;
            if n > 0 && sp(&gs[main[n - 1]], g) && !o.ends_with("\\ ") { o.push_str("\\ "); }
            push(&mut o, &g.s); scripts(&mut o, n + 1);
            if nx.is_some_and(|x| sp(g, x)) { o.push_str("\\ "); }
            n += 1; continue;
        }
        if g.roman { push(&mut o, &format!("\\mathrm{{{}}}", g.s)); }
        else if pair[n] == 1 { push(&mut o, "\\left"); o.push_str(&g.s); }
        else if pair[n] == -1 { push(&mut o, "\\right"); o.push_str(&g.s); }
        else { push(&mut o, if g.s == "\\sqrt" { "\\surd" } else { &g.s }); }
        scripts(&mut o, n + 1);
        n += 1;
    }
    o
}
/// Splits stacked lines (systems, matrices, cases).
fn split(gs: &[G]) -> Vec<Vec<G>> {
    let em = gs.iter().filter(|g| g.oy.is_finite()).map(|g| g.size).fold(0., f32::max);
    let mut v = gs.to_vec();
    v.sort_by(|a, b| a.r.y0.total_cmp(&b.r.y0));
    let mut parts: Vec<Vec<G>> = vec![];
    let mut end = f32::MIN;
    for g in v { if g.r.y0 > end + 0.02 * em { parts.push(vec![]); } end = end.max(g.r.y1); parts.last_mut().unwrap().push(g); }
    let has = |p: &[G]| p.iter().any(|g| (g.oy.is_finite() && g.size > 0.88 * em && g.s != "\\prime") || g.k == K::Frac);
    // limits without a full-size symbol belong to the nearest line
    let mut o: Vec<Vec<G>> = vec![];
    let mut wait: Vec<G> = vec![];
    for (i, p) in parts.iter().enumerate() {
        if has(p) { let mut p = p.clone(); p.append(&mut wait); o.push(p); continue; }
        let b = bounds(p);
        let d1 = if i > 0 { b.y0 - bounds(&parts[i - 1]).y1 } else { f32::MAX };
        let d2 = parts.get(i + 1).map(|q| bounds(q).y0 - b.y1).unwrap_or(f32::MAX);
        if (d1 <= d2 && !o.is_empty()) || i + 1 == parts.len() { match o.last_mut() { Some(l) => l.extend(p.clone()), None => o.push(p.clone()) } } else { wait.extend(p.clone()); }
    }
    o
}
fn rows(gs: Vec<G>) -> String {
    let r = split(&gs);
    if r.len() < 2 { return row(gs, 0); }
    format!("\\begin{{array}}{{c}}{}\\end{{array}}", r.into_iter().map(|l| row(l, 0)).collect::<Vec<_>>().join("\\\\"))
}
/// Splits a line into cells at wide gaps, lined up between rows.
fn cells(rs: Vec<Vec<G>>, em: f32) -> String {
    rs.into_iter().map(|mut l| {
        l.sort_by(|a, b| a.r.x0.total_cmp(&b.r.x0));
        let mut c: Vec<Vec<G>> = vec![vec![]];
        let mut end = f32::MAX;
        for g in l { if g.r.x0 - end > 0.75 * em && g.s != "," { c.push(vec![]); } end = if end == f32::MAX { g.r.x1 } else { end.max(g.r.x1) }; c.last_mut().unwrap().push(g); }
        c.into_iter().map(|c| row(c, 0)).collect::<Vec<_>>().join("&")
    }).collect::<Vec<_>>().join("\\\\")
}
/// Matrices and case lists: a tall bracket holding several lines.
fn blocks(mut gs: Vec<G>) -> Vec<G> {
    for _ in 0..8 {
        let em = gs.iter().filter(|g| g.oy.is_finite()).map(|g| g.size).fold(0., f32::max);
        let mut done = true;
        let opens: Vec<usize> = (0..gs.len()).filter(|&i| gs[i].k == K::Open && gs[i].r.h() > 2.1 * em).collect();
        for i in opens.into_iter().rev() {
            let o = gs[i].clone();
            let cl = (0..gs.len()).filter(|&j| gs[j].k == K::Close && gs[j].r.x0 > o.r.x1 && (gs[j].r.cy() - o.r.cy()).abs() < 0.3 * em && (gs[j].r.h() / o.r.h() - 1.).abs() < 0.2).min_by(|&a, &b| gs[a].r.x0.total_cmp(&gs[b].r.x0));
            if cl.is_none() && o.s != "\\{" { continue; }
            let x1 = cl.map(|j| gs[j].r.x0).unwrap_or(f32::MAX);
            let mut ix: Vec<usize> = (0..gs.len()).filter(|&j| j != i && Some(j) != cl && gs[j].r.x0 > o.r.x1 - 1. && gs[j].r.cx() < x1 && gs[j].r.cy() > o.r.y0 - 0.1 * em && gs[j].r.cy() < o.r.y1 + 0.1 * em).collect();
            let inner: Vec<G> = ix.iter().map(|&j| gs[j].clone()).collect();
            if inner.is_empty() { continue; }
            let rs = split(&inner);
            if rs.len() < 2 { continue; }
            let part = bounds(&inner);
            let body = cells(rs, em);
            let cols = body.split("\\\\").map(|l| l.matches('&').count()).max().unwrap_or(0) + 1;
            let s = match (cl.is_some(), o.s.as_str()) {
                (false, _) => format!("\\begin{{cases}}{body}\\end{{cases}}"),
                (true, "(") if cols == 1 && body.matches("\\\\").count() == 1 => { let (a, b) = body.split_once("\\\\").unwrap(); format!("\\binom{{{a}}}{{{b}}}") }
                (true, "(") => format!("\\begin{{pmatrix}}{body}\\end{{pmatrix}}"),
                (true, "[") => format!("\\begin{{bmatrix}}{body}\\end{{bmatrix}}"),
                (true, _) => format!("\\left{}\\begin{{array}}{{{}}}{body}\\end{{array}}\\right{}", o.s, "c".repeat(cols), gs[cl.unwrap()].s),
            };
            ix.push(i); ix.extend(cl);
            let mut n = 0; gs.retain(|_| { n += 1; !ix.contains(&(n - 1)) });
            gs.push(G { s, k: K::Frac, r: part.union(&o.r), size: em, oy: o.r.cy(), tall: false, roman: false, style: "" });
            done = false; break;
        }
        if done { break; }
    }
    gs
}
fn prep(cs: &[Ch], rules: &[Rect]) -> Vec<G> { accents(bars(brackets(cs.iter().filter_map(glyph).collect()), rules)) }
/// A standalone formula, possibly several aligned lines.
pub fn display(cs: &[Ch], rules: &[Rect]) -> Option<String> {
    let gs = blocks(prep(cs, rules));
    if gs.is_empty() { return None; }
    let r = split(&gs);
    if r.len() < 2 { return Some(row(gs, 0)); }
    let rel = |g: &G| ["=", "\\le", "\\ge", "<", ">", "\\leqslant", "\\geqslant", "\\approx", "\\sim", "\\equiv", "\\to", "\\in"].contains(&g.s.as_str());
    // line rows up on a relation sign that sits at the same place
    let xs: Vec<f32> = r.iter().filter_map(|l| l.iter().filter(|g| rel(g)).map(|g| g.r.x0).min_by(f32::total_cmp)).collect();
    let em = gs.iter().map(|g| g.size).fold(0., f32::max);
    let x = xs.iter().copied().find(|x| xs.iter().filter(|y| (*y - x).abs() < 0.2 * em).count() > 1);
    let l: Vec<String> = r.into_iter().map(|l| match x {
        Some(x) => { let (a, b): (Vec<G>, Vec<G>) = l.into_iter().partition(|g| g.r.x0 < x - 0.2 * em); format!("{}&{}", row(a, 0), row(b, 0)) }
        None => row(l, 0),
    }).collect();
    Some(if x.is_some() { format!("\\begin{{aligned}}{}\\end{{aligned}}", l.join("\\\\")) } else { format!("\\begin{{gathered}}{}\\end{{gathered}}", l.join("\\\\")) })
}

/// Signs that tie a number to a formula.
fn is_op(c: &Ch) -> bool {
    glyph(c).is_some_and(|g| ["=", "<", ">", "+", "-", "/", "\\le", "\\ge", "\\leqslant", "\\geqslant", "\\times", "\\cdot", "\\not", "\\in", "\\ne", "\\to", "\\ll", "\\gg", "\\approx", "\\pm", "\\lesssim"].contains(&g.s.as_str()))
}
#[derive(Clone, Copy, PartialEq)]
enum T { Math, Glue, Text, Gap }
/// Finds formulas inside running text and returns (from, to, LaTeX) ranges of `cs`.
pub fn inline(cs: &[Ch], rules: &[Rect]) -> Vec<(usize, usize, String)> {
    let n = cs.len();
    // usual text size on the page
    let mut sz: Vec<f32> = cs.iter().filter(|c| c.c.is_alphabetic()).map(|c| c.size).collect();
    if sz.is_empty() { return vec![]; }
    sz.sort_by(f32::total_cmp);
    let body = sz[sz.len() / 2];
    let mut t: Vec<T> = cs.iter().map(|c| {
        if c.size <= 0. { return T::Gap; }
        if matches!(c.f, F::Math | F::Bb | F::Cal | F::Frak | F::Ex | F::Abx | F::AbxEx) || plain(c.c).is_some() { return if ",.;:".contains(c.c) && c.f != F::Abx && c.f != F::Ex { T::Glue } else if c.c == '•' || c.c == '□' { T::Text } else { T::Math }; }
        if c.c.is_ascii_digit() || "()[]{}+=<>/|,.;:!'’*-–".contains(c.c) { return T::Glue; }
        if c.c.is_alphabetic() && c.c.is_ascii() { return T::Text; }
        if matches!(c.c, 'α'..='ω' | 'Γ' | 'Δ' | 'Θ' | 'Λ' | 'Ξ' | 'Π' | 'Σ' | 'Φ' | 'Ψ' | '\u{3a9}' | '\u{2126}' | '\u{2206}' | '\u{394}' | 'ϵ' | 'ϕ') { return T::Math; }
        match sym(c.c) { Some((_, K::Accent)) => T::Glue, Some(_) if !"•□■§†‡&%#$_…".contains(c.c) => T::Math, _ => T::Text }
    }).collect();
    // single italic letters are variables; short upright words inside formulas are names
    let mut i = 0;
    while i < n {
        if t[i] != T::Text || !cs[i].c.is_alphabetic() { i += 1; continue; }
        let mut j = i;
        while j < n && t[j] == T::Text && cs[j].c.is_alphabetic() && (cs[j].size / cs[i].size - 1.).abs() < 0.1 && (cs[j].oy - cs[i].oy).abs() < 0.1 * body { j += 1; }
        let w: String = cs[i..j].iter().map(|c| c.c).collect();
        let near = |k: Option<usize>| k.and_then(|k| t.get(k)).copied();
        let p = near(i.checked_sub(1)); let q = near(Some(j));
        let script = cs[i].size < 0.85 * body && ((i > 0 && p == Some(T::Math) && cs[i - 1].size > 1.1 * cs[i].size) || (i > 2 && p == Some(T::Gap) && (cs[i - 1].c == '\n') && t[i - 3] == T::Math && cs[i - 3].size > 1.1 * cs[i].size));
        if j - i == 1 && cs[i].f == F::Italic && !(cs[i].c == 'a' && p != Some(T::Glue) && q != Some(T::Glue)) { t[i] = T::Math; }
        else if j - i == 1 && cs[i].bold && cs[i].f == F::Text && {
            let nx = (i + 1..n).find(|&k| t[k] != T::Gap); let pv = (0..i).rev().find(|&k| t[k] != T::Gap);
            nx.is_some_and(|k| k == i + 1 && t[k] == T::Glue && cs[k].size < 0.8 * cs[i].size) || (nx.is_some_and(|k| "),".contains(cs[k].c) && !cs[k].bold) && pv.is_some_and(|k| "(,".contains(cs[k].c) && !cs[k].bold && cs[k].f != F::Text))
        } { t[i] = T::Math; }
        else if j - i == 1 && cs[i].bold && cs[i].f == F::Text && ((i + 1..n).find(|&k| t[k] != T::Gap).is_some_and(|k| t[k] == T::Math || "=(,".contains(cs[k].c)) || (0..i).rev().find(|&k| t[k] != T::Gap).is_some_and(|k| t[k] == T::Math)) { t[i] = T::Math; }
        else if j - i == 1 && cs[i].bold && i > 1 && matches!(cs[i - 1].c, '(' | ',') && t[i - 2] == T::Math && q == Some(T::Glue) { t[i] = T::Math; }
        else if j - i <= 6 && j + 1 < n && p == Some(T::Glue) && matches!(cs[i - 1].c, '(' | '{' | '[') && cs[j].c == '(' && (cs[j + 1].f != F::Text) { for k in i..j { t[k] = T::Glue; } }
        else if j - i <= 6 && (j..n.min(j + 3)).find(|&k| t[k] != T::Gap).is_some_and(|k| t[k] == T::Math && cs[k].size < 0.85 * cs[i].size && cs[k].ink.x0 - cs[j - 1].ink.x1 < 0.2 * body && cs[k].oy > cs[i].oy + 0.05 * body) { for k in i..j { t[k] = T::Glue; } }
        else if script { for k in i..j { t[k] = T::Glue; } }
        else if NAMES.contains(&w.as_str()) && w != "End" && w != "mod" { for k in i..j { t[k] = T::Glue; } }
        i = j.max(i + 1);
    }
    for r in rules.iter().filter(|r| r.w() < 6. * body) {
        let hit = |up: bool| -> Vec<usize> { (0..n).filter(|&k| t[k] != T::Gap && cs[k].ink.cx() > r.x0 && cs[k].ink.cx() < r.x1 && if up { r.y0 - cs[k].ink.y1 > -1. && r.y0 - cs[k].ink.y1 < 0.45 * body } else { cs[k].ink.y0 - r.y1 > -1. && cs[k].ink.y0 - r.y1 < 0.45 * body }).collect() };
        let (u, d) = (hit(true), hit(false));
        if !u.is_empty() && !d.is_empty() && u.iter().chain(&d).all(|&k| cs[k].c.is_ascii_digit() || t[k] != T::Text) { for k in u.into_iter().chain(d) { t[k] = T::Math; } }
    }
    let brk = |a: &Ch, b: &Ch| {
        let (dx, dy) = (b.ink.x0 - a.ink.x1, b.oy - a.oy);
        if a.f == F::Ex || b.f == F::Ex { return dx > 2.5 * body || dx < -6. * body || (b.ink.cy() - a.ink.cy()).abs() > 2.5 * body; }
        if dx > 2.6 * body { return true; }
        if dy > 0.75 * body && dx < 0. {
            let bar = rules.iter().any(|r| r.y0 > a.oy - 0.5 * body && r.y1 < b.oy && r.x0 < b.ink.cx() && r.x1 > b.ink.cx() && r.x0 < a.ink.cx() + body);
            return !(bar || (dx > -1.6 * body && dy < 1.3 * body && b.size < 0.88 * body));
        }
        dy.abs() > 1.6 * body || (dx < -1.2 * body && dy.abs() > 0.75 * body && dy < 0. && dx < -4. * body)
    };
    let mut out = vec![];
    let mut i = 0;
    while i < n {
        if t[i] != T::Math { i += 1; continue; }
        // grow both ways over digits, brackets and signs
        let stop = |a: usize, b: usize| -> bool { // a..b are consecutive visible characters
            if brk(&cs[a], &cs[b]) { return true; }
            let gap = b > a + 1;
            let pv = (0..a).rev().find(|&k| t[k] != T::Gap);
            gap && ((cs[a].c == '.' && cs[b].c != '.' && !pv.is_some_and(|k| cs[k].c == '.')) || (cs[a].c == ';' || (cs[a].c == ':' && cs[a].f == F::Text && cs[b].ink.x0 - cs[a].ink.x1 > 0.3 * body && pv.is_some_and(|k| cs[a].ink.x0 - cs[k].ink.x1 < 0.2 * body))))
        };
        let floor = out.last().map(|o: &(usize, usize, String)| o.1).unwrap_or(0);
        let mut a = i;
        loop {
            let mut k = a; let mut f = None;
            while k > floor { k -= 1; if t[k] != T::Gap { f = Some(k); break; } }
            match f { Some(k) if t[k] == T::Glue && !stop(k, a) && !",.;:!".contains(cs[k].c) => a = k, Some(k) if t[k] == T::Glue && !stop(k, a) && cs[k].c == ',' && a - k <= 3 => a = k, _ => break }
        }
        let mut b = i;
        loop {
            let mut k = b + 1;
            while k < n && t[k] == T::Gap { k += 1; }
            if k < n && (t[k] == T::Math || t[k] == T::Glue) && !stop(b, k) { b = k } else { break }
        }
        if cs[a].c == '(' && a > floor && t[a - 1] == T::Text && cs[a - 1].c.is_alphabetic() && !brk(&cs[a - 1], &cs[a]) {
            let mut k = a - 1;
            while k > floor && t[k - 1] == T::Text && cs[k - 1].c.is_alphabetic() { k -= 1; }
            if a - k <= 6 { a = k; }
        }
        // "TOL = 0.1": the word before a relation belongs to it
        if is_op(&cs[a]) && !matches!(cs[a].c, '+' | '-' | '−' | '/') && let Some(e) = (floor..a).rev().find(|&k| t[k] != T::Gap) && t[e] == T::Text && cs[e].c.is_alphabetic() && !brk(&cs[e], &cs[a]) {
            let mut k = e;
            while k > floor && t[k - 1] == T::Text && cs[k - 1].c.is_alphabetic() { k -= 1; }
            if e - k <= 7 { a = k; }
        }
        let next = b + 1;
        let num = |k: usize| t[k] == T::Glue && (cs[k].c.is_ascii_digit() || (cs[k].c == '.' && k > 0 && k + 1 < n && cs[k - 1].c.is_ascii_digit() && cs[k + 1].c.is_ascii_digit()));
        // trim punctuation and brackets that belong to the sentence
        loop {
            let (mut st, mut bad) = (vec![], vec![]);
            for k in a..=b { if t[k] == T::Gap || matches!(cs[k].f, F::Ex | F::Abx) { continue; } match cs[k].c { '(' | '[' | '{' => st.push(k), ')' | ']' | '}' => { if st.pop().is_none() { bad.push(k) } } _ => {} } }
            let first = |k: usize| t[k] == T::Gap || ",.;:!)]}'’-–".contains(cs[k].c) && t[k] != T::Math;
            let last = |k: usize| t[k] == T::Gap || ",.;:([{-–".contains(cs[k].c) && t[k] != T::Math;
            if a < b && (first(a) || (st.contains(&a) && t[a] != T::Math)) { a += 1; }
            else if b > a && (last(b) || (bad.contains(&b) && t[b] != T::Math)) { b -= 1; }
            // "2. x" and "3 x": a number from the sentence
            else if a < b && num(a) && {
                let mut k = a; while k < b && num(k) { k += 1; }
                let mut q = k; while q < b && (t[q] == T::Gap || ",.;:".contains(cs[q].c)) { q += 1; }
                q > k && st.is_empty() && bad.is_empty() && !is_op(&cs[q])
            } { while a < b && (num(a) || t[a] == T::Gap || ",.;:".contains(cs[a].c)) { a += 1; } }
            else { break; }
        }
        if (a..=b).any(|k| t[k] == T::Math && !"∗†‡§·⋆".contains(cs[k].c)) || (a..=b).filter(|&k| t[k] == T::Math).count() > 1 {
            let area = cs[a..=b].iter().filter(|c| c.size > 0.).fold(cs[a].ink, |r, c| r.union(&c.ink)).pad(2., 0.5 * body);
            let rs: Vec<Rect> = rules.iter().filter(|r| r.x0 > area.x0 - 2. && r.x1 < area.x1 + 2. && r.y0 > area.y0 && r.y1 < area.y1).copied().collect();
            // a symbol we cannot name, or an accented letter in a name: keep the plain text
            let lost = cs[a..=b].iter().any(|c| c.size > 0. && c.f != F::Ex && c.f != F::AbxEx && glyph(c).is_none());
            let one = b == a && cs[a].c.is_ascii_alphabetic() && matches!(cs[a].f, F::Text | F::Italic | F::Math) && !cs[a].bold;
            let name = (a..=b).all(|k| t[k] != T::Math || cs[k].f == F::Italic) && (a..=b).any(|k| glyph(&cs[k]).is_some_and(|g| g.k == K::Accent));
            let s = if lost || one || name { String::new() } else { row(prep(&cs[a..=b], &rs), 0) };
            if !s.is_empty() { out.push((a, b + 1, s)); }
        }
        i = next.max(i + 1);
    }
    // TeX only breaks a formula after a relation, an operator or inside brackets, so glue such halves together
    let mut j: Vec<(usize, usize, String, usize)> = vec![];
    for (a, b, s) in out {
        if let Some(p) = j.last_mut() && (p.3..a).all(|k| t[k] == T::Gap) {
            let e = (p.0..p.3).rev().find(|&k| t[k] != T::Gap).unwrap();
            let open = p.2.matches('(').count() > p.2.matches(')').count() || p.2.matches("\\{").count() > p.2.matches("\\}").count();
            if ENDS.iter().any(|x| p.2.ends_with(x)) || (open && cs[a].oy > cs[e].oy) { push(&mut p.2, &s); p.3 = b; continue; }
        }
        j.push((a, b, s, b));
    }
    j.into_iter().map(|x| (x.0, x.3, x.2)).collect()
}
const ENDS: [&str; 30] = ["=", "<", ">", "+", "-", ":", "\\in", "\\le", "\\ge", "\\subset", "\\subseteq", "\\to", "\\times", "\\cdot", "\\cup", "\\cap", "\\sim", "\\simeq", "\\cong", "\\equiv", "\\approx", "\\ne", "\\otimes", "\\oplus", "\\mapsto", "\\setminus", "\\circ", "\\wedge", "\\Rightarrow", "|"];
/// A detected formula box that stands on its own line, widened to everything it cut off. None if it sits inside a sentence.
pub fn standalone(cs: &[Ch], b: &Rect) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    let v: Vec<&Ch> = cs.iter().filter(|c| c.size > 0.).collect();
    let mut inn: Vec<bool> = v.iter().map(|c| { let h = b.pad(4., 4.).has(c.ink.cx(), c.ink.cy()); if h { r = Some(r.map_or(c.ink, |r| r.union(&c.ink))); } h }).collect();
    let mut r = r?;
    let em = v.iter().zip(&inn).filter(|x| *x.1).map(|x| x.0.size).fold(0., f32::max);
    let in_words = v.iter().enumerate().filter(|(k, c)| inn[*k] && matches!(c.f, F::Text | F::Italic) && c.c.is_alphabetic()).count();
    if in_words * 2 > inn.iter().filter(|x| **x).count() { return None; }
    loop {
        let mut grew = false;
        for (k, c) in v.iter().enumerate() {
            if inn[k] || c.ink.cy() < r.y0 || c.ink.cy() > r.y1 { continue; }
            let gap = (c.ink.x0 - r.x1).max(r.x0 - c.ink.x1);
            if gap > 0.85 * em { continue; }
            // letters of an ordinary word next to it: this is running text
            let word = matches!(c.f, F::Text | F::Italic) && c.c.is_alphabetic() && c.size > 0.85 * em && [k.wrapping_sub(1), k + 1].iter().any(|&q| v.get(q).is_some_and(|d| matches!(d.f, F::Text | F::Italic) && d.c.is_alphabetic() && (d.oy - c.oy).abs() < 1.));
            if word && { let (mut a, mut z) = (k, k); while a > 0 && v[a - 1].c.is_alphabetic() && v[a].ink.x0 - v[a - 1].ink.x1 < 0.28 * em && v[a - 1].oy == c.oy { a -= 1; } while z + 1 < v.len() && v[z + 1].c.is_alphabetic() && v[z + 1].ink.x0 - v[z].ink.x1 < 0.28 * em && v[z + 1].oy == c.oy { z += 1; } let w: String = v[a..=z].iter().map(|c| c.c).collect(); !NAMES.contains(&w.as_str()) } { return None; }
            inn[k] = true; r = r.union(&c.ink); grew = true;
        }
        if !grew { return Some(r); }
    }
}
/// Page text as words, where each formula is one word written as LaTeX.
pub fn words(cs: &[Ch], rules: &[Rect], boxes: &[Rect], skip: &[Rect], text: impl Fn(&[Ch]) -> Vec<Word>) -> Vec<Word> {
    let money = cs.iter().any(|c| c.c == '$');
    let (o1, o2) = if money { ("\\(", "\\)") } else { ("$", "$") };
    let mut out = vec![];
    let mut taken = vec![false; cs.len()];
    for b in boxes {
        let ix: Vec<usize> = (0..cs.len()).filter(|&i| !taken[i] && cs[i].size > 0. && b.pad(4., 4.).has(cs[i].ink.cx(), cs[i].ink.cy())).collect();
        let part: Vec<Ch> = ix.iter().map(|&i| cs[i].clone()).collect();
        if !part.iter().any(|c| c.size > 0.) { continue; }
        let rs: Vec<Rect> = rules.iter().filter(|r| b.pad(6., 6.).has(r.cx(), r.cy())).copied().collect();
        if let Some(s) = display(&part, &rs) && !s.is_empty() {
            let r = part.iter().filter(|c| c.size > 0.).fold(None, |a: Option<Rect>, c| Some(a.map_or(c.ink, |a| a.union(&c.ink)))).unwrap_or(*b);
            for i in ix { taken[i] = true; }
            out.push(Word { t: format!("$${s}$$"), r });
        }
    }
    // the rest, in reading runs, leaving tables as plain text
    for i in 0..cs.len() { if skip.iter().any(|r| r.has(cs[i].ink.cx(), cs[i].ink.cy())) { taken[i] = true; } }
    let rest: Vec<Ch> = cs.iter().zip(&taken).filter(|x| !x.1).map(|x| x.0.clone()).collect();
    let table: Vec<Ch> = cs.iter().filter(|c| skip.iter().any(|r| r.has(c.ink.cx(), c.ink.cy()))).cloned().collect();
    out.extend(text(&table));
    let mut at = 0;
    for (a, b, s) in inline(&rest, rules) {
        out.extend(text(&rest[at..a]));
        // the box of the main line, so scripts do not disturb line grouping
        let v: Vec<&Ch> = rest[a..b].iter().filter(|c| c.size > 0.).collect();
        let em = v.iter().filter(|c| c.f != F::Ex).map(|c| c.size).fold(0., f32::max);
        let main = v.iter().find(|c| c.f != F::Ex && c.c != '√' && !(c.cm && c.c == 'p') && c.size > 0.88 * em).or(v.first()).unwrap();
        let (x0, x1) = v.iter().fold((f32::MAX, f32::MIN), |q, c| (q.0.min(c.ink.x0), q.1.max(c.ink.x1)));
        out.push(Word { t: format!("{o1}{s}{o2}"), r: Rect { x0, y0: main.oy - 0.75 * em, x1, y1: main.oy + 0.22 * em } });
        at = b;
    }
    out.extend(text(&rest[at..]));
    out
}
/// Does the page hold real math? Ordinary papers also use a few Greek letters, so this looks for math fonts or a fair number of math signs.
pub fn present(cs: &[Ch]) -> bool {
    let font = cs.iter().filter(|c| c.size > 0. && !c.sym && !"•□·×±−".contains(c.c) && (matches!(c.f, F::Math | F::Bb | F::Cal | F::Frak | F::Ex | F::Abx) || plain(c.c).is_some())).count();
    let sign = cs.iter().filter(|c| matches!(c.c, '∈' | '∑' | '∫' | '⊂' | '⊆' | '∀' | '∃' | '∇' | '∂' | 'ℝ')).count();
    font >= 5 || sign >= 3
}
