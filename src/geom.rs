#[derive(Clone, Copy, Debug, Default)]
pub struct Rect { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32 }
impl Rect {
    pub fn w(&self) -> f32 { self.x1 - self.x0 }
    pub fn h(&self) -> f32 { self.y1 - self.y0 }
    pub fn area(&self) -> f32 { self.w().max(0.) * self.h().max(0.) }
    pub fn cx(&self) -> f32 { (self.x0 + self.x1) / 2. }
    pub fn cy(&self) -> f32 { (self.y0 + self.y1) / 2. }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1 }
    pub fn union(&self, o: &Rect) -> Rect { Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) } }
    pub fn inter(&self, o: &Rect) -> f32 { (self.x1.min(o.x1) - self.x0.max(o.x0)).max(0.) * (self.y1.min(o.y1) - self.y0.max(o.y0)).max(0.) }
    pub fn pad(&self, x: f32, y: f32) -> Rect { Rect { x0: self.x0 - x, y0: self.y0 - y, x1: self.x1 + x, y1: self.y1 + y } }
}
/// RGB, 8 bit
pub struct Img { pub w: usize, pub h: usize, pub d: Vec<u8> }
impl Img {
    pub fn sub(&self, r: &Rect) -> (Img, f32, f32) {
        let (x0, y0) = ((r.x0.max(0.) as usize).min(self.w - 1), (r.y0.max(0.) as usize).min(self.h - 1));
        let (x1, y1) = ((r.x1.max(0.) as usize).clamp(x0 + 1, self.w), (r.y1.max(0.) as usize).clamp(y0 + 1, self.h));
        let mut d = Vec::with_capacity((x1 - x0) * (y1 - y0) * 3);
        for y in y0..y1 { d.extend(&self.d[(y * self.w + x0) * 3..(y * self.w + x1) * 3]); }
        (Img { w: x1 - x0, h: y1 - y0, d }, x0 as f32, y0 as f32)
    }
    /// Cuts out `r` and scales it to w x h, averaging when shrinking. Returns RGB as f32 0..255.
    pub fn crop(&self, r: &Rect, w: usize, h: usize) -> Vec<f32> {
        let mut o = vec![0f32; w * h * 3];
        let (sx, sy) = (r.w() / w as f32, r.h() / h as f32);
        let (nx, ny) = ((sx.ceil() as usize).clamp(1, 6), (sy.ceil() as usize).clamp(1, 6));
        for y in 0..h { for x in 0..w {
            let mut a = [0f32; 3];
            for j in 0..ny { for i in 0..nx {
                let fx = (r.x0 + (x as f32 + (i as f32 + 0.5) / nx as f32) * sx - 0.5).clamp(0., self.w as f32 - 1.);
                let fy = (r.y0 + (y as f32 + (j as f32 + 0.5) / ny as f32) * sy - 0.5).clamp(0., self.h as f32 - 1.);
                let (x0, y0) = (fx as usize, fy as usize);
                let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
                let (u, v) = (fx - x0 as f32, fy - y0 as f32);
                for c in 0..3 {
                    let g = |x: usize, y: usize| self.d[(y * self.w + x) * 3 + c] as f32;
                    a[c] += (g(x0, y0) * (1. - u) + g(x1, y0) * u) * (1. - v) + (g(x0, y1) * (1. - u) + g(x1, y1) * u) * v;
                }
            } }
            for c in 0..3 { o[(y * w + x) * 3 + c] = a[c] / (nx * ny) as f32; }
        } }
        o
    }
}
