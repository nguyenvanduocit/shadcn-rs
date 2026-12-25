//! What a target of the frame shows, entry by entry, and where two of them
//! differ (ADR-0016, D519): the canvas and every layer's texture are drawn
//! again only there, so a small change costs its own pixels whatever holds
//! it. Pure: what a layer's texture holds is compared with what it must
//! hold, never with what the last frame meant to draw.

use std::sync::Arc;

use super::clips::mapped;
use super::damage::{Rect, group, hold};

/// One entry (a chunk, or a layer's composite) as its target shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Mark {
    /// Which entry it is.
    pub key: u64,
    /// Everything that decides its pixels, but for a layer what that layer
    /// holds (`inner`).
    pub sig: u64,
    /// The target's pixels it may touch.
    pub rect: Rect,
    /// A layer's: what it holds, and where that shows in the target.
    pub inner: Option<Inner>,
}

/// What a composited layer holds, and how its texels reach its target.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Inner {
    pub marks: Arc<Marks>,
    /// Its texture's corner in its own space.
    pub origin: (i32, i32),
    /// Its space to its target's, when that scales or turns it.
    pub map: Option<[f32; 6]>,
    /// Its target's corner.
    pub target: (i32, i32),
    /// Its composite blurs it: a texel shows where the blur takes it, so a
    /// change shows anywhere in it.
    pub blurred: bool,
}

/// What a layer's texture holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Marks {
    /// What decides every texel: its size and where its clips end.
    pub space: u64,
    pub size: (u32, u32),
    /// Its entries, in the order drawn.
    pub entries: Vec<Mark>,
    /// The boxes something in it blurs or filters what lies below in: a
    /// change that meets one shows in all of it.
    pub reads: Vec<Rect>,
}

impl Marks {
    /// The whole texture.
    pub(super) fn bounds(&self) -> Rect {
        Rect {
            x0: 0,
            y0: 0,
            x1: i32::try_from(self.size.0).unwrap_or(i32::MAX),
            y1: i32::try_from(self.size.1).unwrap_or(i32::MAX),
        }
    }

    /// The texels that differ from `old` to this, merged as a frame's damage
    /// is, `None` for all of them.
    pub(super) fn changed_from(&self, old: &Self) -> Option<Vec<Rect>> {
        if self.space != old.space || self.size != old.size {
            return None;
        }
        let mut rects = Vec::new();
        let same_entries = self.entries.len() == old.entries.len()
            && self.entries.iter().zip(&old.entries).all(|(a, b)| a.key == b.key);
        if same_entries {
            for (new, old) in self.entries.iter().zip(&old.entries) {
                new.changed_from(old, &mut rects);
            }
        } else {
            let mut gone: crate::hash::Map<u64, &Mark> = old.entries.iter().map(|m| (m.key, m)).collect();
            for new in &self.entries {
                match gone.remove(&new.key) {
                    Some(old) => new.changed_from(old, &mut rects),
                    None => rects.push(new.rect),
                }
            }
            rects.extend(gone.into_values().map(|m| m.rect));
        }
        let bounds = self.bounds();
        // Merged first: a merge may reach a box that none met alone.
        let rects = hold(&self.reads, group(rects, bounds), bounds);
        // As much as the whole of it (a scroll): one pass over it, not a
        // part for each entry.
        let area = rects.iter().fold(0_i64, |sum, r| sum.saturating_add(r.area()));
        (area < bounds.area()).then_some(rects)
    }
}

impl Mark {
    /// Where its target differs once it shows this for `old`, into `rects`.
    pub(super) fn changed_from(&self, old: &Self, rects: &mut Vec<Rect>) {
        if self.sig == old.sig && self.rect == old.rect {
            match (&self.inner, &old.inner) {
                (None, None) => return,
                (Some(new), Some(was)) => {
                    if Arc::ptr_eq(&new.marks, &was.marks) || new.marks == was.marks {
                        return;
                    }
                    if !new.blurred
                        && let Some(inside) = new.marks.changed_from(&was.marks)
                    {
                        rects.extend(
                            inside
                                .into_iter()
                                .filter_map(|r| new.shown_at(r))
                                .map(|r| r.intersect(&self.rect)),
                        );
                        return;
                    }
                }
                _ => {}
            }
        }
        rects.push(old.rect);
        rects.push(self.rect);
    }
}

impl Inner {
    /// Where the texels `r` show in the target.
    fn shown_at(&self, r: Rect) -> Option<Rect> {
        if r.is_empty() {
            return None;
        }
        // One texel more each way where they are resampled.
        let reach = i32::from(self.map.is_some());
        let own = [
            r.x0.saturating_add(self.origin.0).saturating_sub(reach),
            r.y0.saturating_add(self.origin.1).saturating_sub(reach),
            r.x1.saturating_add(self.origin.0).saturating_add(reach),
            r.y1.saturating_add(self.origin.1).saturating_add(reach),
        ]
        .map(crate::convert::i32_to_f32);
        let shown = self.map.map_or(own, |m| mapped(own, m));
        let shown = Rect::covering(shown)?;
        Some(Rect {
            x0: shown.x0.saturating_sub(self.target.0).saturating_sub(reach),
            y0: shown.y0.saturating_sub(self.target.1).saturating_sub(reach),
            x1: shown.x1.saturating_sub(self.target.0).saturating_add(reach),
            y1: shown.y1.saturating_sub(self.target.1).saturating_add(reach),
        })
    }
}
