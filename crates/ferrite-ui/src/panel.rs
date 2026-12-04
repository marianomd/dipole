//! What the drawing code needs from a panel: the ST7789 on the radio (st7789.rs), a frame buffer on the
//! host (sim.rs). Portrait, 240 x 320, RGB565.

pub const W: i32 = 240;
pub const H: i32 = 320;

pub trait Panel {
    /// Inclusive; starts a RAM write. Pixels then fill it row by row.
    fn window(&mut self, x0: i32, y0: i32, x1: i32, y1: i32);
    /// `count` pixels of one colour.
    fn push(&mut self, color: u16, count: u32);
    fn push_buf(&mut self, px: &[u16]);
    /// Move a full-width band in panel memory: positive rows down, negative rows up.
    /// The caller overwrites the exposed rows. False leaves every pixel unchanged.
    fn scroll_by(&mut self, _top: i32, _height: i32, _rows: i32) -> bool { false }
    /// Move a full-width band down in panel memory. The exposed rows are overwritten by the caller.
    /// False when unsupported or an overlay covers the band; never moves pixels in that case.
    fn scroll_down(&mut self, top: i32, height: i32, rows: i32) -> bool {
        rows >= 0 && self.scroll_by(top, height, rows)
    }
    /// Restore ordinary addressing before a different screen replaces the scrolling screen.
    fn scroll_reset(&mut self) {}
    /// The text just drawn into the box (x0, y0)-(x1, y1) inclusive, before its pixels: for the simulator's
    /// end-to-end tests, which read the screen as text. Panels ignore it (the radio's inlines to nothing).
    #[inline(always)]
    fn text_hint(&mut self, _x0: i32, _y0: i32, _x1: i32, _y1: i32, _s: &[u8]) {}
    /// The font and colours of the text whose [`Panel::text_hint`] comes next (LINK-19.5: the readback's screen
    /// texts). Panels ignore it.
    #[inline(always)]
    fn text_style(&mut self, _f: &'static crate::font4::Font4, _fg: u16, _bg: u16) {}
    /// A mask (an icon, a dot) about to be drawn in the box (x0, y0)-(x1, y1) inclusive, in `c` (LINK-19.5's
    /// listener: the screen as drawn). Panels ignore it.
    #[inline(always)]
    fn mask_hint(&mut self, _x0: i32, _y0: i32, _x1: i32, _y1: i32, _c: u16) {}
    /// This panel only reads the texts (LINK-19.5's listener): the drawing stops after each text's hint, no glyph
    /// is rasterised. Only the listener says so.
    #[inline(always)]
    fn text_only(&self) -> bool {
        false
    }
    /// The rows y0..y1 this panel keeps; drawing may skip the others. A band of an off-screen canvas keeps a few
    /// (canvas.rs); the panel itself keeps all, which compiles to nothing.
    #[inline(always)]
    fn rows(&self) -> (i32, i32) {
        (0, H)
    }
    /// Input (a key or knob step) is waiting: a long redraw that can be finished later (the scope's bars, home's
    /// strip) stops here, so the input is handled first (SCOPE-14). Only the radio's panel ever says so.
    #[inline(always)]
    fn input_pending(&self) -> bool {
        false
    }
    /// Drawing here is off the screen already (a band of a canvas): a canvas inside draws straight into it.
    #[inline(always)]
    fn offscreen(&self) -> bool {
        false
    }
    /// A canvas recording its drawing to replay into each band (DISP-29): the drawing primitives go there instead.
    #[inline(always)]
    fn rec(&mut self) -> Option<&mut dyn crate::canvas::Record> {
        None
    }
}

/// Paint around an opaque rounded overlay without touching its pixels. The screen underneath keeps
/// updating; unlike drawing it and then the popup, this never briefly erases the popup's text.
pub struct Occluded<'a> {
    panel: &'a mut dyn Panel,
    rect: (i32, i32, i32, i32),
    radius: i32,
    win: (i32, i32, i32, i32),
    cur: (i32, i32),
    pass: bool,
}

impl<'a> Occluded<'a> {
    pub fn new(panel: &'a mut dyn Panel, rect: (i32, i32, i32, i32), radius: i32) -> Self {
        Self { panel, rect, radius, win: (0, 0, 0, 0), cur: (0, 0), pass: true }
    }

    fn span(&mut self, left: usize) -> (i32, i32, usize, bool) {
        let (x, y) = self.cur;
        let mut n = left.min((self.win.2 - x + 1) as usize);
        let (hx, hy, hw, hh) = self.rect;
        let mut show = true;
        if (hy..hy + hh).contains(&y) {
            let dy = (y - hy).min(hy + hh - 1 - y);
            let r = self.radius.min(hw / 2).min(hh / 2).max(0);
            let mut inset = 0;
            if dy < r {
                // The same half-pixel circle as Gfx::fill_r, including its transparent corners.
                let v = 2 * (r - dy) - 1;
                let mut u = 0;
                while 4 * (u + 1) * (u + 1) <= 4 * r * r - v * v { u += 1; }
                inset = r - u;
            }
            let (a, b) = (hx + inset, hx + hw - inset);
            if x < a { n = n.min((a - x) as usize); }
            else if x < b { n = n.min((b - x) as usize); show = false; }
        }
        self.cur.0 += n as i32;
        if self.cur.0 > self.win.2 { self.cur = (self.win.0, y + 1); }
        (x, y, n, show)
    }
}

impl Panel for Occluded<'_> {
    fn scroll_by(&mut self, top: i32, height: i32, rows: i32) -> bool {
        let (_, y, _, h) = self.rect;
        (top + height <= y || top >= y + h) && self.panel.scroll_by(top, height, rows)
    }
    fn window(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.win = (x0, y0, x1, y1);
        self.cur = (x0, y0);
        let (x, y, w, h) = self.rect;
        self.pass = x1 < x || x0 >= x + w || y1 < y || y0 >= y + h;
        if self.pass { self.panel.window(x0, y0, x1, y1); }
    }
    fn push(&mut self, color: u16, count: u32) {
        if self.pass { return self.panel.push(color, count); }
        let mut left = count as usize;
        while left > 0 {
            let (x, y, n, show) = self.span(left);
            if show { self.panel.window(x, y, x + n as i32 - 1, y); self.panel.push(color, n as u32); }
            left -= n;
        }
    }
    fn push_buf(&mut self, mut px: &[u16]) {
        if self.pass { return self.panel.push_buf(px); }
        while !px.is_empty() {
            let (x, y, n, show) = self.span(px.len());
            if show { self.panel.window(x, y, x + n as i32 - 1, y); self.panel.push_buf(&px[..n]); }
            px = &px[n..];
        }
    }
    fn text_hint(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, s: &[u8]) { self.panel.text_hint(x0, y0, x1, y1, s); }
    fn text_style(&mut self, f: &'static crate::font4::Font4, fg: u16, bg: u16) { self.panel.text_style(f, fg, bg); }
    fn mask_hint(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u16) { self.panel.mask_hint(x0, y0, x1, y1, c); }
    fn text_only(&self) -> bool { self.panel.text_only() }
    fn rows(&self) -> (i32, i32) { self.panel.rows() }
    fn input_pending(&self) -> bool { self.panel.input_pending() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fb::FrameBuffer, gfx::Gfx};

    #[test]
    fn scrolling_preserves_fixed_rows_and_an_overlapping_popup_blocks_it() {
        let mut fb=FrameBuffer::new();
        for y in 0..H { fb.fill(0,y,W,1,y as u16+1); }
        let before=fb.px.clone();
        assert!(fb.scroll_down(144,78,3));
        assert_eq!(&fb.px[..144*240],&before[..144*240]);
        assert_eq!(&fb.px[222*240..],&before[222*240..]);
        assert_eq!(&fb.px[147*240..222*240],&before[144*240..219*240]);
        let saved=fb.px.clone();
        assert!(!Occluded::new(&mut fb,(10,150,220,30),4).scroll_down(144,78,3));
        assert!(!Occluded::new(&mut fb,(10,150,220,30),4).scroll_by(144,78,-3));
        assert_eq!(fb.px,saved,"scroll must never move an overlay");
        assert!(Occluded::new(&mut fb,(10,260,220,30),4).scroll_down(144,78,3));
    }

    #[test]
    fn occluded_chunked_pixels_match_composition_and_keep_rounded_corners_live() {
        let mut actual = FrameBuffer::new();
        actual.fill_r(10, 8, 20, 16, 4, 0x55aa);
        let pixels: std::vec::Vec<u16> = (0..1102).map(|i| i as u16 + 7).collect();
        {
            let mut masked = Occluded::new(&mut actual, (10, 8, 20, 16), 4);
            masked.window(1, 2, 38, 30);
            masked.push(0x1234, 37);
            for chunk in pixels[37..].chunks(73) { masked.push_buf(chunk); }
            masked.window(70, 2, 79, 2);
            masked.push(0xabcd, 10);
        }
        let mut expected = FrameBuffer::new();
        expected.window(1, 2, 38, 30);
        expected.push(0x1234, 37);
        expected.push_buf(&pixels[37..]);
        expected.fill_r(10, 8, 20, 16, 4, 0x55aa);
        expected.window(70, 2, 79, 2);
        expected.push(0xabcd, 10);
        assert!(actual.px == expected.px, "mask must match drawing the popup last, without overwriting it");
    }
}
