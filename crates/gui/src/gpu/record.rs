//! The quad pipeline's instance records (ADR-0016): typed, compact, and
//! written as `u32` words, a plain-old-data layout `bytemuck` casts to bytes
//! with no copy and no `unsafe` of ours. A record starts with its kind and
//! flags, then its state slot (`shaders.wgsl`'s `vs_main` reads the
//! transform, clip and effect from the slot), then its colour as four
//! halves and its geometry in its chunk's paint space, physical pixels.
//!
//! | record | words | bytes |
//! | --- | --- | --- |
//! | glyph or icon from an atlas | 8 | 32 |
//! | rectangle | 8 | 32 |
//! | rounded rectangle | 12 | 48 |
//! | its corners a superellipse | +1 | +4 |
//! | band (border, ring) | 20 | 80 |
//! | shadow | 21 | 84 |
//! | image | 16 | 64 |
//! | its corners a superellipse (shadow, image) | +1 | +4 |
//! | gradient | 16 + 3 a stop | |
//! | what lies below, read back (backdrop, blended border) | 27 | 108 |
//! | a shadow, image or colour glyph through a scale or turn | 14 + its own | |
//!
//! The 256-byte primitive it replaces held all of them in sixteen `vec4`s.

pub(crate) const KIND_SOLID: u32 = 0;
pub(crate) const KIND_SHADOW: u32 = 1;
pub(crate) const KIND_GRADIENT: u32 = 2;
pub(crate) const KIND_MONO: u32 = 3;
pub(crate) const KIND_COLOR: u32 = 4;
pub(crate) const KIND_IMAGE: u32 = 5;
pub(crate) const KIND_MASK: u32 = 6;
pub(crate) const KIND_LAYER: u32 = 7;
pub(crate) const KIND_TEXT_THROUGH: u32 = 8;
pub(crate) const KIND_LCD: u32 = 9;
pub(crate) const KIND_READ: u32 = 10;
pub(crate) const KIND_THROUGH: u32 = 11;

/// What a read record does with what lies below (its head's bits 16..24).
pub(crate) const READ_BACKDROP: u32 = 0;
pub(crate) const READ_DARKEN: u32 = 1;
pub(crate) const READ_LIGHTEN: u32 = 2;

/// A record's head word: its kind in the low byte, then (by kind) a count or
/// an atlas page at bit 8, a stop count or a read mode at bit 16 (a byte
/// each), a glyph's gamma rows at bit 16 (luminance) and 20, 24, 28 (red,
/// green, blue; four bits each). The shaders decode with these.
pub(crate) const HEAD_KIND_MASK: u32 = 0xff;
pub(crate) const ARG_LOW_SHIFT: u32 = 8;
pub(crate) const ARG_HIGH_SHIFT: u32 = 16;
pub(crate) const ARG_MASK: u32 = 0xff;
pub(crate) const ROW_LUM_SHIFT: u32 = 16;
pub(crate) const ROW_R_SHIFT: u32 = 20;
pub(crate) const ROW_G_SHIFT: u32 = 24;
pub(crate) const ROW_B_SHIFT: u32 = 28;
pub(crate) const ROW_MASK: u32 = 0xf;
/// Two 16-bit halves in a word: the low one, then the high one at this shift.
pub(crate) const PAIR_SHIFT: u32 = 16;
pub(crate) const PAIR_MASK: u32 = 0xffff;

/// A solid record has radii (a text-through one: a background; a layer: a mask).
pub(crate) const F_RADII: u32 = 1 << 8;
/// A solid record has an inner rectangle cut out (text-through: a gradient;
/// layer: sample within the foreground filter's valid scratch texels).
pub(crate) const F_INNER: u32 = 1 << 9;
/// A solid record's corners curve as CSS's `superellipse(k)`, `k` its last word.
pub(crate) const F_CURVE: u32 = 1 << 10;

/// A gradient or text-through record's gradient moves: after its stops, its
/// tile where it starts, then how far position 1 is from there.
pub(crate) const F_SLIDES: u32 = 1 << 24;

/// `v` as an IEEE half, rounded to nearest, ties to even.
pub(crate) fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = (bits >> 16) & 0x8000;
    let exp = (bits >> 23) & 0xff;
    let mant = bits & 0x007f_ffff;
    let h = if exp == 0xff {
        // Infinity or NaN.
        0x7c00 | if mant == 0 { 0 } else { 0x200 }
    } else if exp >= 143 {
        0x7c00
    } else if exp > 112 {
        let h = (exp.saturating_sub(112) << 10) | (mant >> 13);
        let rest = mant & 0x1fff;
        if rest > 0x1000 || (rest == 0x1000 && h & 1 == 1) {
            h.saturating_add(1)
        } else {
            h
        }
    } else if exp >= 102 {
        let m = mant | 0x0080_0000;
        let shift = 126_u32.saturating_sub(exp);
        let h = m >> shift;
        let half_bit = 1_u32 << shift.saturating_sub(1);
        let rest = m & ((1_u32 << shift).saturating_sub(1));
        if rest > half_bit || (rest == half_bit && h & 1 == 1) {
            h.saturating_add(1)
        } else {
            h
        }
    } else {
        0
    };
    u16::try_from(sign | h).unwrap_or(0)
}

/// A straight colour as two words of halves (`unpack2x16float`).
pub(crate) fn color(c: [f32; 4]) -> [u32; 2] {
    let pack = |a: f32, b: f32| u32::from(half(a)) | (u32::from(half(b)) << PAIR_SHIFT);
    [pack(c[0], c[1]), pack(c[2], c[3])]
}

fn f(v: [f32; 4]) -> [u32; 4] {
    v.map(f32::to_bits)
}

fn pair(a: u32, b: u32) -> u32 {
    (a & PAIR_MASK) | ((b & PAIR_MASK) << PAIR_SHIFT)
}

/// A gradient's stops: an offset and a straight colour each.
pub(crate) type Stops = Vec<(f32, [f32; 4])>;

/// A glyph or icon read from an atlas page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glyph {
    pub kind: u32,
    pub page: u32,
    /// Gamma table rows: the colour's luminance, then red, green, blue
    /// (subpixel text).
    pub rows: [u32; 4],
    pub slot: u32,
    pub color: [f32; 4],
    /// Its top left (physical, in its space) and size.
    pub at: (f32, f32),
    pub size: (u32, u32),
    /// Where it lies on its atlas page.
    pub texel: (u32, u32),
}

impl Glyph {
    pub(crate) fn words(&self) -> [u32; 8] {
        let [lum, r, g, b] = self.rows.map(|v| v.min(ROW_MASK));
        let head = (self.kind & HEAD_KIND_MASK)
            | ((self.page & ARG_MASK) << ARG_LOW_SHIFT)
            | (lum << ROW_LUM_SHIFT)
            | (r << ROW_R_SHIFT)
            | (g << ROW_G_SHIFT)
            | (b << ROW_B_SHIFT);
        let [c0, c1] = color(self.color);
        [
            head,
            self.slot,
            c0,
            c1,
            self.at.0.to_bits(),
            self.at.1.to_bits(),
            pair(self.size.0, self.size.1),
            pair(self.texel.0, self.texel.1),
        ]
    }
}

/// A rectangle, a rounded one, or what lies between two (a border).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Solid {
    pub slot: u32,
    pub color: [f32; 4],
    pub rect: [f32; 4],
    pub radii: Option<[f32; 4]>,
    /// The rectangle cut out of it and its radii.
    pub inner: Option<([f32; 4], [f32; 4])>,
    /// Its corners' curve, CSS's superellipse parameter; `None` is round.
    pub curve: Option<f32>,
}

impl Solid {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        let curve = self.curve.filter(|k| (k - 1.0).abs() > f32::EPSILON);
        let radii = self
            .radii
            .or((self.inner.is_some() || curve.is_some()).then_some([0.0; 4]));
        let flags = radii.map_or(0, |_| F_RADII) | self.inner.map_or(0, |_| F_INNER) | curve.map_or(0, |_| F_CURVE);
        let [c0, c1] = color(self.color);
        out.extend([KIND_SOLID | flags, self.slot, c0, c1]);
        out.extend(f(self.rect));
        if let Some(r) = radii {
            out.extend(f(r));
        }
        if let Some((rect, r)) = self.inner {
            out.extend(f(rect));
            out.extend(f(r));
        }
        if let Some(k) = curve {
            out.push(k.to_bits());
        }
    }
}

/// A box shadow: the shape it casts (with its radii), the box casting it,
/// its blur's sigma.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shadow {
    pub slot: u32,
    pub color: [f32; 4],
    pub shape: [f32; 4],
    pub shape_radii: [f32; 4],
    pub caster: [f32; 4],
    pub caster_radii: [f32; 4],
    pub sigma: f32,
    /// The corners' curve (the caster's and the shadow's); `None` is round.
    pub curve: Option<f32>,
}

impl Shadow {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        let curve = self.curve.filter(|k| (k - 1.0).abs() > f32::EPSILON);
        let [c0, c1] = color(self.color);
        out.extend([KIND_SHADOW | curve.map_or(0, |_| F_CURVE), self.slot, c0, c1]);
        out.extend(f(self.shape));
        out.extend(f(self.shape_radii));
        out.extend(f(self.caster));
        out.extend(f(self.caster_radii));
        out.push(self.sigma.to_bits());
        if let Some(k) = curve {
            out.push(k.to_bits());
        }
    }
}

/// Stops inline: an offset and a colour each.
fn push_stops(out: &mut Vec<u32>, stops: &[(f32, [f32; 4])]) {
    for (offset, c) in stops {
        out.push(offset.to_bits());
        out.extend(color(*c));
    }
}

/// A gradient filling a rounded rectangle, along `line` (physical).
#[derive(Clone, Debug)]
pub(crate) struct Gradient {
    pub slot: u32,
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub line: [f32; 4],
    pub stops: Stops,
    pub sliding: Option<Sliding>,
}

/// A gradient's tile where it starts, and how far position 1 is from there.
pub(crate) type Sliding = ([f32; 4], f32);

fn slides(sliding: Option<Sliding>) -> u32 {
    sliding.map_or(0, |_| F_SLIDES)
}

fn push_sliding(out: &mut Vec<u32>, sliding: Option<Sliding>) {
    if let Some((tile, room)) = sliding {
        out.extend(f(tile));
        out.push(room.to_bits());
    }
}

impl Gradient {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        let n = u32::try_from(self.stops.len().min(255)).unwrap_or(0);
        let head = KIND_GRADIENT | (n << ARG_LOW_SHIFT) | slides(self.sliding);
        out.extend([head, self.slot, 0, 0]);
        out.extend(f(self.rect));
        out.extend(f(self.radii));
        out.extend(f(self.line));
        push_stops(out, self.stops.get(..255).unwrap_or(&self.stops));
        push_sliding(out, self.sliding);
    }
}

/// An image covering a rounded rectangle, the whole of it landing on `placed`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Image {
    pub slot: u32,
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub placed: [f32; 4],
    /// The corners' curve; `None` is round.
    pub curve: Option<f32>,
}

impl Image {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        let curve = self.curve.filter(|k| (k - 1.0).abs() > f32::EPSILON);
        out.extend([KIND_IMAGE | curve.map_or(0, |_| F_CURVE), self.slot, 0, 0]);
        out.extend(f(self.rect));
        out.extend(f(self.radii));
        out.extend(f(self.placed));
        if let Some(k) = curve {
            out.push(k.to_bits());
        }
    }
}

/// What lies below a box, read back into a texture (`frame.rs`'s `Read`)
/// and shown inside its shape: filtered (a backdrop), or blended with a
/// colour (a border, `inner` cut out of it).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Read {
    pub slot: u32,
    /// [`READ_BACKDROP`], [`READ_DARKEN`] or [`READ_LIGHTEN`].
    pub mode: u32,
    /// The colour blended (straight).
    pub color: [f32; 4],
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub inner: Option<([f32; 4], [f32; 4])>,
    /// Where the texture's first texel lies in the window, physical.
    pub origin: [f32; 2],
    /// Window pixels a texel of the texture covers (a blur reads it scaled down).
    pub level: f32,
    /// `saturate(k)` of a backdrop.
    pub saturate: f32,
    pub curve: f32,
    /// The texels of the texture that hold what was read.
    pub valid: [f32; 2],
}

impl Read {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        let flags = self.inner.map_or(0, |_| F_INNER) | ((self.mode & ARG_MASK) << ARG_HIGH_SHIFT);
        let [c0, c1] = color(self.color);
        out.extend([KIND_READ | flags, self.slot, c0, c1]);
        out.extend(f(self.rect));
        out.extend(f(self.radii));
        let (inner, inner_radii) = self.inner.unwrap_or(([0.0; 4], [0.0; 4]));
        out.extend(f(inner));
        out.extend(f(inner_radii));
        out.extend([
            self.origin[0].to_bits(),
            self.origin[1].to_bits(),
            self.level.to_bits(),
            self.saturate.to_bits(),
            self.curve.to_bits(),
            self.valid[0].to_bits(),
            self.valid[1].to_bits(),
        ]);
    }
}

/// Text showing a fill through its glyphs: its region, the node's
/// background beneath, and where the gradient shows.
#[derive(Clone, Debug)]
pub(crate) struct TextThrough {
    pub slot: u32,
    pub region: [f32; 4],
    pub background: Option<([f32; 4], [f32; 4])>,
    /// Where it shows, its line, its stops.
    pub fill: Option<([f32; 4], [f32; 4], Stops)>,
    pub sliding: Option<Sliding>,
}

impl TextThrough {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        let n = self
            .fill
            .as_ref()
            .map_or(0, |f| u32::try_from(f.2.len().min(255)).unwrap_or(0));
        let flags = self.background.map_or(0, |_| F_RADII)
            | self.fill.as_ref().map_or(0, |_| F_INNER)
            | (n << ARG_HIGH_SHIFT)
            | slides(self.sliding);
        let (c, bg) = self.background.unwrap_or(([0.0; 4], [0.0; 4]));
        let [c0, c1] = color(c);
        out.extend([KIND_TEXT_THROUGH | flags, self.slot, c0, c1]);
        out.extend(f(self.region));
        out.extend(f(bg));
        let (shown, line, stops) = self.fill.clone().unwrap_or(([0.0; 4], [0.0; 4], Vec::new()));
        out.extend(f(shown));
        out.extend(f(line));
        push_stops(out, stops.get(..255).unwrap_or(&stops));
        push_sliding(out, self.sliding);
    }
}

/// A Gaussian runs in the read pass. Colour operations use the same
/// representation in that pass and in the layer composite.
pub(super) fn color_filter(filter: crate::style::Filter) -> Option<[f32; 2]> {
    use crate::style::Filter;
    match filter {
        Filter::Brightness(k) => Some([1.0, k]),
        Filter::Grayscale(a) => Some([2.0, a]),
        Filter::Blur(_) => None,
    }
}

/// A layer composited: its quad, source region, inverse transform, mask
/// and ordered colour operations after the last blur.
#[derive(Clone, Debug)]
pub(crate) struct Layer<'a> {
    pub slot: u32,
    pub opacity: f32,
    pub quad: [f32; 4],
    pub region: [f32; 4],
    pub inverse: [f32; 6],
    pub colors: &'a [crate::style::Filter],
    pub filtered_texture: bool,
    pub mask: Option<([f32; 4], Stops)>,
}

impl Layer<'_> {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        let n = self
            .mask
            .as_ref()
            .map_or(0, |m| u32::try_from(m.1.len().min(255)).unwrap_or(0));
        let flags = self.mask.as_ref().map_or(0, |_| F_RADII)
            | if self.filtered_texture { F_INNER } else { 0 }
            | (n << ARG_HIGH_SHIFT);
        let [c0, c1] = color([0.0, 0.0, 0.0, self.opacity.clamp(0.0, 1.0)]);
        out.extend([KIND_LAYER | flags, self.slot, c0, c1]);
        out.extend(f(self.quad));
        out.extend(f(self.region));
        out.extend(self.inverse.map(f32::to_bits));
        let colors = || self.colors.iter().copied().filter_map(color_filter);
        out.push(u32::try_from(colors().count()).unwrap_or(u32::MAX));
        let (line, stops) = self.mask.clone().unwrap_or(([0.0; 4], Vec::new()));
        out.extend(f(line));
        push_stops(out, stops.get(..255).unwrap_or(&stops));
        out.extend(colors().flat_map(|pair| pair.map(f32::to_bits)));
    }
}

/// A shadow, an image or a colour glyph seen through a scale or a turn:
/// each pixel of the target averages what it covers of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Through<'a> {
    pub slot: u32,
    /// The pixels it may touch in its target.
    pub quad: [f32; 4],
    /// From its target's pixels into its own space.
    pub inverse: [f32; 6],
    /// Its own record.
    pub record: &'a [u32],
}

impl Through<'_> {
    pub(crate) fn push(&self, out: &mut Vec<u32>) {
        out.extend([KIND_THROUGH, self.slot, 0, 0]);
        out.extend(f(self.quad));
        out.extend(self.inverse.map(f32::to_bits));
        out.extend(self.record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_round_to_nearest() {
        assert_eq!(half(0.0), 0);
        assert_eq!(half(1.0), 0x3c00);
        assert_eq!(half(-2.0), 0xc000);
        assert_eq!(half(0.5), 0x3800);
        assert_eq!(half(65504.0), 0x7bff);
        assert_eq!(half(1e6), 0x7c00);
        // The smallest subnormal half, and a value just past half of it.
        assert_eq!(half(5.960_464_5e-8), 1);
        assert_eq!(half(3.0e-8), 1);
        // Every byte of a colour comes back within half a step.
        for v in 0..=255_u8 {
            let x = f32::from(v) / 255.0;
            let h = half(x);
            let back = {
                let e = (h >> 10) & 0x1f;
                let m = f32::from(h & 0x3ff);
                if e == 0 {
                    m * 2f32.powi(-24)
                } else {
                    (1.0 + m / 1024.0) * 2f32.powi(i32::from(e) - 15)
                }
            };
            assert!((back - x).abs() * 255.0 < 0.5, "{v}: {x} -> {back}");
        }
    }

    #[test]
    fn a_glyph_is_eight_words_and_a_rounded_rect_twelve() {
        let g = Glyph {
            kind: KIND_MONO,
            page: 1,
            rows: [2, 0, 0, 0],
            slot: 7,
            color: [0.0, 0.0, 0.0, 1.0],
            at: (1.0, 2.0),
            size: (5, 9),
            texel: (100, 200),
        };
        assert_eq!(g.words().len(), 8);
        let mut out = Vec::new();
        Solid {
            slot: 0,
            color: [1.0; 4],
            rect: [0.0, 0.0, 10.0, 10.0],
            radii: Some([2.0; 4]),
            inner: None,
            curve: None,
        }
        .push(&mut out);
        assert_eq!(out.len(), 12);
        // A squircle carries its curve in one word more.
        let mut out = Vec::new();
        Solid {
            slot: 0,
            color: [1.0; 4],
            rect: [0.0, 0.0, 10.0, 10.0],
            radii: Some([2.0; 4]),
            inner: None,
            curve: Some(2.0),
        }
        .push(&mut out);
        assert_eq!(out.len(), 13);
        assert_eq!(out[0] & F_CURVE, F_CURVE);
        assert_eq!(f32::from_bits(out[12]), 2.0);
    }
}
