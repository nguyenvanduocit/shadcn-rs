//! Windowed images and clips with roving focus, range selection, and a viewer.
use super::image_generation::focus_item;
use super::image_loader::{column, picture, row};
use super::video_generation::{VideoPlayerProps, video_player};
use crate::evals::scores_parts::OnePress;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{each, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, FocusHandle, ImageSource, Key, NamedKey, Registry, Role, Signal};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use shadcn::{
    MessageScrollerDefaultScrollPosition, MessageScrollerProps, MessageScrollerScrollAlign,
    MessageScrollerScrollOptions, message_scroller, message_scroller_provider,
};
use std::{collections::BTreeSet, rc::Rc};

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MediaKind {
    /// Image.
    #[default]
    Image,
    /// Video.
    Video,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MediaFilter {
    /// All.
    #[default]
    All,
    /// Image.
    Image,
    /// Video.
    Video,
}
/// An image or clip and the small decoded preview used by its tile.
#[derive(Clone, Debug, Default)]
pub struct MediaItem {
    /// Stable id used by selection and the viewer.
    pub id: String,
    /// Media type.
    pub kind: MediaKind,
    /// Title or description.
    pub title: String,
    /// Full image or latest decoded video frame.
    pub src: Option<ImageSource>,
    /// Small thumbnail used before full pixels arrive.
    pub thumbnail_src: Option<ImageSource>,
    /// Original URL supplied by the host.
    pub url: Option<String>,
    /// Unix seconds in UTC, when known.
    pub created_at: Option<i64>,
    /// Clip duration in seconds.
    pub duration: Option<f64>,
}
// Pictures compare by their shared pixels and the duration by its bits, so equality is total.
impl PartialEq for MediaItem {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.kind == other.kind
            && self.title == other.title
            && self.src == other.src
            && self.thumbnail_src == other.thumbnail_src
            && self.url == other.url
            && self.created_at == other.created_at
            && self.duration.map(f64::to_bits) == other.duration.map(f64::to_bits)
    }
}
impl Eq for MediaItem {}
/// Builds a host-connected video player for a gallery item.
pub type MediaVideoView = Rc<dyn Fn(MediaItem) -> Element>;
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct MediaGalleryProps {
    /// Items.
    pub items: Value<Vec<MediaItem>>,
    /// Loading.
    pub loading: Value<bool>,
    /// Filter.
    pub filter: Bind<MediaFilter>,
    /// Selected.
    pub selected: Bind<Vec<String>>,
    /// On download.
    pub on_download: Option<Callback<Vec<MediaItem>>>,
    /// On delete.
    pub on_delete: Option<Callback<Vec<MediaItem>>>,
    /// Group by day.
    pub group_by_day: Value<bool>,
    /// Now.
    pub now: Value<Option<i64>>,
    /// Video view.
    pub video_view: Option<MediaVideoView>,
}
impl Default for MediaGalleryProps {
    fn default() -> Self {
        Self {
            items: Value::Fixed(Vec::new()),
            loading: Value::Fixed(false),
            filter: Bind::default(),
            selected: Bind::default(),
            on_download: None,
            on_delete: None,
            group_by_day: Value::Fixed(true),
            now: Value::Fixed(None),
            video_view: None,
        }
    }
}
impl MediaGalleryProps {
    setters!(filter: Bind<MediaFilter>, selected: Bind<Vec<String>>, video_view: Option<MediaVideoView>);
    /// Bind items to a value or getter.
    #[must_use]
    pub fn items<M>(mut self, value: impl IntoValue<Vec<MediaItem>, M>) -> Self {
        self.items = value.into_value();
        self
    }

    /// Bind loading to a value or getter.
    #[must_use]
    pub fn loading<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loading = value.into_value();
        self
    }

    /// Register the download handler.
    #[must_use]
    pub fn on_download(mut self, f: impl Fn(Vec<MediaItem>) + 'static) -> Self {
        self.on_download = Some(Callback::from(f));
        self
    }

    /// Register the delete handler.
    #[must_use]
    pub fn on_delete(mut self, f: impl Fn(Vec<MediaItem>) + 'static) -> Self {
        self.on_delete = Some(Callback::from(f));
        self
    }

    /// Bind group by day to a value or getter.
    #[must_use]
    pub fn group_by_day<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.group_by_day = value.into_value();
        self
    }

    /// Bind now to a value or getter.
    #[must_use]
    pub fn now<M>(mut self, value: impl IntoValue<Option<i64>, M>) -> Self {
        self.now = value.into_value();
        self
    }
}
impl MediaGalleryProps {
    /// Initial filter when locally owned.
    pub fn default_filter(mut self, value: MediaFilter) -> Self {
        self.filter = self.filter.with_default(value);
        self
    }
    /// Observe filter changes.
    pub fn on_filter_change(mut self, action: impl Into<Callback<MediaFilter>>) -> Self {
        self.filter = self.filter.on_change(action);
        self
    }
}
impl MediaGalleryProps {
    /// Initial selected when locally owned.
    pub fn default_selected(mut self, value: Vec<String>) -> Self {
        self.selected = self.selected.with_default(value);
        self
    }
    /// Observe selected changes.
    pub fn on_selected_change(mut self, action: impl Into<Callback<Vec<String>>>) -> Self {
        self.selected = self.selected.on_change(action);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
struct GalleryRow {
    key: String,
    day: Option<Option<i64>>,
    items: Vec<MediaItem>,
}

fn visible(items: &[MediaItem], filter: MediaFilter) -> Vec<MediaItem> {
    items
        .iter()
        .filter(|item| match filter {
            MediaFilter::All => true,
            MediaFilter::Image => item.kind == MediaKind::Image,
            MediaFilter::Video => item.kind == MediaKind::Video,
        })
        .cloned()
        .collect()
}
fn arrange(items: &[MediaItem], columns: usize, group: bool) -> Vec<GalleryRow> {
    let mut rows = Vec::new();
    let mut previous = None;
    let mut first = true;
    let by_day = group && items.iter().any(|item| item.created_at.is_some());
    let mut items = items.iter().peekable();
    while let Some(item) = items.next() {
        let day = item.created_at.map(|n| n.div_euclid(86_400));
        let header = if by_day && (first || previous != day) {
            Some(day)
        } else {
            None
        };
        first = false;
        previous = day;
        let mut cells = vec![item.clone()];
        while cells.len() < columns
            && items
                .peek()
                .is_some_and(|next| !by_day || next.created_at.map(|n| n.div_euclid(86_400)) == day)
        {
            if let Some(next) = items.next() {
                cells.push(next.clone());
            }
        }
        rows.push(GalleryRow {
            key: item.id.clone(),
            day: header,
            items: cells,
        });
    }
    rows
}
fn day_label(day: i64, now: Option<i64>) -> String {
    let today = now
        .or_else(|| {
            gui::clock::wall_time()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .and_then(|d| i64::try_from(d.as_secs()).ok())
        })
        .map(|n| n.div_euclid(86_400));
    if today == Some(day) {
        "Today".into()
    } else if today.and_then(|d| d.checked_sub(1)) == Some(day) {
        "Yesterday".into()
    } else {
        crate::observability::parts::civil_date(day).unwrap_or_else(|| "Unknown date".into())
    }
}
fn media_name(item: &MediaItem) -> String {
    if item.title.is_empty() {
        match item.kind {
            MediaKind::Image => "Image",
            MediaKind::Video => "Video",
        }
        .into()
    } else {
        item.title.clone()
    }
}

/// Mount the gallery. Only rows intersecting the scroll window build thumbnails.
pub fn media_gallery(p: MediaGalleryProps) -> Element {
    component(move || {
         let c=use_chatcn();
         let filter=use_model(p.filter.clone());
         let selected=use_model(p.selected.clone());
         let input=p.items.clone();
         let all=Computed::new(move || {
             let mut ids=BTreeSet::new();
             let mut data:Vec<_>=read(&input).into_iter().filter(|row|ids.insert(row.id.clone())).collect();
             data.sort_by(|a,b|b.created_at.cmp(&a.created_at));data
         });
         let view=Computed::new(move ||all.with(|v|visible(v,filter.get().unwrap_or_default())));
         let columns=Signal::new(3_usize);
         let group=p.group_by_day.clone();
         let rows=Computed::new(move ||view.with(|v|arrange(v,columns.get(),read(&group))));
         let all_keys=Computed::new(move ||all.with(|items|items.iter().map(|x|x.id.clone()).collect::<BTreeSet<_>>()));
         let _selection_prune=gui::watch(move ||all_keys.get(),move |valid,_|{
             if !selected.is_controlled() {
                 let mut current=selected.get_untracked().unwrap_or_default();
                 let before=current.len();
                 current.retain(|id|valid.contains(id));
                 if current.len()!=before {selected.set(current);}
             }
         });
         let picked=Computed::new(move ||all_keys.with(|valid|selected.get().unwrap_or_default().into_iter().filter(|id|valid.contains(id)).collect::<BTreeSet<_>>()));
         let focus=Signal::new(None::<String>);
         let anchor=Signal::new(None::<String>);
         let foci=Registry::<(String,FocusHandle)>::new();
         let viewed=Signal::new(None::<String>);
         let open=Signal::new(false);
         let view_id=Computed::new(move || {
             let id=focus.get();
             view.with(|items|id.filter(|id|items.iter().any(|im|im.id==*id)).or_else(||items.first().map(|im|im.id.clone())))
         });
         let item=Computed::new(move || {
             let id=viewed.get()?;
             view.with(|v|v.iter().find(|im|im.id==id).cloned())
         });
         let _close=gui::watch(move ||item.with(Option::is_some),move |available,_|if !available{open.set(false);});
         let toggle=move |id:String,range:bool| {
             let mut found=picked.get_untracked();
             if range {
                 let before=anchor.get_untracked();
                 let span=view.with_untracked(|items|{
                     let a=before.and_then(|id|items.iter().position(|i|i.id==id));
                     let b=items.iter().position(|i|i.id==id);
                     a.zip(b).map(|(a,b)|items.iter().skip(a.min(b)).take(a.abs_diff(b)+1).map(|im|im.id.clone()).collect::<Vec<_>>())
                 });
                 if let Some(span)=span{found.extend(span);}else{found.insert(id.clone());anchor.set(Some(id));}
             } else {
                 if !found.remove(&id) {found.insert(id.clone());}
                 anchor.set(Some(id));
             }
             selected.set(found.into_iter().collect());
         };
         let open_at=move |id:String|{viewed.set(Some(id));open.set(true);};
         let viewer_move=move |next:bool|{
             let id=viewed.get_untracked();
             let target=view.with_untracked(|items|{
                 let at=items.iter().position(|i|Some(&i.id)==id.as_ref())?;
                 let i=if next{(at+1)%items.len()}else{(at+items.len()-1)%items.len()};
                 items.get(i).map(|i|i.id.clone())
             });
             if let Some(id)=target {viewed.set(Some(id));}
         };
         let (loading,counts,empty,announcement,body,viewer)=(p.loading.clone(),p.loading.clone(),p.loading.clone(),p.loading.clone(),p.clone(),p.clone());
         let payload=move ||all.with_untracked(|v|v.iter().filter(|im|picked.with_untracked(|p|p.contains(&im.id))).cloned().collect::<Vec<_>>());
         let guard=OnePress::new(||());
         let direction=primitives::use_direction(None);
         column(10.0).named("media-gallery").width(pct(100.0))
             .child(row(8.0).aria_label(Some("Filter media".to_owned()))
                 .children([(MediaFilter::All,"All"),(MediaFilter::Image,"Images"),(MediaFilter::Video,"Videos")]
                     .map(|(kind,word)|{
                         let loading=counts.clone();
                         button(ButtonVariant::Ghost,ButtonSize::Sm)
                             .into_div()
                             .aria_pressed(move ||Some(gui::Toggled::from(filter.get().unwrap_or_default()==kind)))
                             .child(text_bound(move ||if read(&loading){word.to_owned()}else {
                                 let n=all.with(|v|v.iter().filter(|i|match kind {MediaFilter::All=>true,MediaFilter::Image=>i.kind==MediaKind::Image,MediaFilter::Video=>i.kind==MediaKind::Video}).count());
                                 format!("{word} {n}")
                             }))
                             .on_click(move |_|{filter.set(kind);focus.set(None);anchor.set(None);})
                     }))
                 .child(show({let loading=p.loading.clone();move ||!read(&loading)&&picked.with(|p|!p.is_empty())},move ||{
                     let download=p.on_download.clone();
                     let delete=p.on_delete.clone();
                     row(4.0).child(text_bound(move ||format!("{} selected",picked.with(BTreeSet::len))))
                         .when_some(download,|d,f|d.child(button(ButtonVariant::Outline,ButtonSize::Xs).named("media-gallery-download")
                             .child(text("Download")).on_click(move |_|guard.run(||{let v=payload();if !v.is_empty(){f.call(v);}}))))
                         .when_some(delete,|d,f|d.child(button(ButtonVariant::Destructive,ButtonSize::Xs).named("media-gallery-delete")
                             .child(text("Delete")).on_click(move |_|guard.run(||{let v=payload();if !v.is_empty(){f.call(v);}}))))
                         .child(button(ButtonVariant::Ghost,ButtonSize::Xs).child(text("Clear selection")).on_click(move |_|{selected.set(Vec::new());anchor.set(None);}))
                 })))
             .child(show(move ||read(&loading),move ||{
                 column(8.0).named("media-gallery-loading").child(text("Loading media"))
                     .child(row(6.0).children((0..3).map(|_|div().width(pct(30.0)).aspect_ratio(1.0)
                         .aria_hidden(true).radius(move ||c.get().radius.md).background(move ||Some(c.get().inset)))))
             }))
             .child(show(move ||!read(&empty)&&view.with(Vec::is_empty),||text("No media in this view").named("media-gallery-empty")))
             .child(show({let l=body.loading.clone();move ||!read(&l)&&view.with(|items|!items.is_empty())},move ||{
                 let now=body.now.clone();
                 message_scroller_provider(MessageScrollerProps::default().default_scroll_position(MessageScrollerDefaultScrollPosition::Start),
                     move |scroller|{
                         let scroll=scroller.clone();
                         let focus_next=move |id:String| {
                             let row=rows.with_untracked(|rows|rows.iter().position(|r|r.items.iter().any(|im|im.id==id)));
                             focus.set(Some(id.clone()));
                             if let Some(row)=row {scroll.scroll_to_message(row,MessageScrollerScrollOptions::default().align(MessageScrollerScrollAlign::Nearest));}
                             focus_item(foci,&id);
                             gui::after_layout(move ||focus_item(foci,&id));
                         };
                         message_scroller().height(342.0)
                             .child(scroller.viewport(move ||rows.get(),|r:&GalleryRow|(&r.key,false),move |_,line|{
                                 let now=now.clone();
                                 column(6.0).role(Role::Row)
                                     .child(show(move ||line.with(|r|r.day.is_some()),move ||{
                                         let now=now.clone();
                                         text_bound(move ||line.with(|r|r.day.flatten()).map_or_else(||"Unknown date".to_owned(),|day|day_label(day,read(&now))))
                                             .font_weight(600).text_size(13.0).text_color(move ||c.get().fg_muted)
                                     }))
                                     .child(row(8.0).child(each(move ||line.with(|r|r.items.clone()),|item|item.id.clone(),move |entry|{
                                         let handle=FocusHandle::new();
                                         foci.register((entry.key(),handle));
                                         let interaction=Interaction::new();
                                         let chosen=move ||picked.with(|set|set.contains(&entry.key()));
                                         let tag=move ||entry.with_item(|im|im.kind);
                                         div().role(Role::Cell).width(move ||pct(if columns.get()==2 {47.0}else if columns.get()==4{23.0}else{31.0}))
                                             .child(div().named("media-gallery-tile").role(Role::Button)
                                                 .focusable().track_focus(handle).interaction(interaction)
                                                 .tab_stop(move ||view_id.get().as_ref()==Some(&entry.key()))
                                                 .aria_label(move ||Some(format!("{} · {}{}",entry.with_item(media_name),
                                                     if picked.with(BTreeSet::is_empty){"Open"}else{"Select"},
                                                     if chosen(){" · Selected"}else{""})))
                                                 .aria_selected(move ||Some(chosen()))
                                                 .position(Position::Relative).aspect_ratio(1.0).width(pct(100.0))
                                                 .radius(move ||c.get().radius.md).overflow(Overflow::Hidden)
                                                 .background(move ||Some(c.get().inset))
                                                 .ring(move ||(chosen()||interaction.focus_visible()).then(||Ring::new(2.0,c.get().accent)))
                                                 .on_click(move |e|{
                                                     let id=entry.key();focus.set(Some(id.clone()));
                                                     if !picked.with_untracked(BTreeSet::is_empty)||e.modifiers.shift||e.modifiers.primary(){
                                                         toggle(id,e.modifiers.shift);
                                                     } else {open_at(id);}
                                                 })
                                                 .on_key_down(move |e|{
                                                     if e.is(NamedKey::Enter){open_at(entry.key());return true;}
                                                     if e.is(NamedKey::Space){if !e.repeat{toggle(entry.key(),e.modifiers.shift);}return true;}
                                                     false
                                                 })
                                                 .child(picture(move ||entry.with_item(|im|im.thumbnail_src.clone().or_else(||im.src.clone())),move ||entry.with_item(media_name)))
                                                 .child(text_bound(move ||if tag()==MediaKind::Video{"Video".into()}else{String::new()})
                                                     .position(Position::Absolute).bottom(4.0).left(4.0).aria_hidden(true).pass_through())
                                                 .child(button(ButtonVariant::Outline,ButtonSize::IconXs).named("media-gallery-select")
                                                     .into_div().tab_stop(false).aria_hidden(true).focus_on_press(|_|false)
                                                     .position(Position::Absolute).top(6.0).right(6.0)
                                                     .child(text_bound(move ||if chosen(){"✓"}else{"○"}.to_owned()))
                                                     .on_click(move |e|{
                                                         let id=entry.key();
                                                         focus.set(Some(id.clone()));
                                                         handle.focus();
                                                         toggle(id,e.modifiers.shift);
                                                     })))
                                     })))
                             }).gap(10.0).viewport(move |v|{
                                 let focus_next=focus_next.clone();
                                 v.named("media-gallery-grid").role(Role::Grid).aria_label("Media items")
                                     .on_measured(move |gui::Placed { bounds: b, .. }|columns.set(if b.width<375.0{2}else if b.width>=680.0{4}else{3}))
                                     .on_key_down(move |e|{
                                         if e.is(NamedKey::Escape){selected.set(Vec::new());anchor.set(None);return true;}
                                         if e.modifiers.primary()&&matches!(&e.key,Key::Character(ch) if ch.eq_ignore_ascii_case("a")){
                                             let ids=view.with_untracked(|items|items.iter().map(|im|im.id.clone()).collect::<Vec<_>>());
                                             let mut selection=picked.get_untracked();selection.extend(ids);selected.set(selection.into_iter().collect());return true;
                                         }
                                         let id=view_id.get_untracked();
                                         let target=view.with_untracked(|items|{
                                             let from=items.iter().position(|i|Some(&i.id)==id.as_ref()).unwrap_or(0);
                                             let max=items.len().saturating_sub(1);
                                             let step=columns.get_untracked();
                                             let back=(e.is(NamedKey::ArrowLeft)&&direction.get()==Direction::Ltr)||(e.is(NamedKey::ArrowRight)&&direction.get()==Direction::Rtl);
                                             let at=if back{from.saturating_sub(1)}
                                                 else if e.is(NamedKey::ArrowLeft)||e.is(NamedKey::ArrowRight){(from+1).min(max)}
                                                 else if e.is(NamedKey::ArrowUp){from.saturating_sub(step)}
                                                 else if e.is(NamedKey::ArrowDown){(from+step).min(max)}
                                                 else if e.is(NamedKey::Home){0}
                                                 else if e.is(NamedKey::End){max}
                                                 else{return None;};
                                             items.get(at).map(|im|im.id.clone())
                                         });
                                         if let Some(id)=target{focus_next(id);true}else{false}
                                     })
                             }))
                     })
             }))
             .child(crate::conversation::parts::announcer("media-gallery-announcement",move ||if read(&announcement){String::new()}
                 else{format!("{} selected",picked.with(BTreeSet::len))}))
             .child(dialog(DialogSize::Xl,"Media viewer",move |panel|panel.child(
                 column(8.0).named("media-gallery-viewer").on_key_down(move |e|if e.is(NamedKey::ArrowLeft){viewer_move(false);true}
                     else if e.is(NamedKey::ArrowRight){viewer_move(true);true}else{false})
                     .child(text_bound(move ||item.with(|im|im.as_ref().map(media_name).unwrap_or_default())))
                     .child(gui::component::dynamic_view(move ||item.with(|i|i.as_ref().map(|i|(i.id.clone(),i.kind))),move |choice| {
                         if choice.as_ref().is_some_and(|(_,kind)|*kind==MediaKind::Video) {
                             if let Some((render,im))=viewer.video_view.as_ref().zip(item.get_untracked()){return render(im);}
                             return video_player(VideoPlayerProps::default()
                                 .frame(move ||item.with(|i|i.as_ref().and_then(|i|i.src.clone())))
                                 .poster(move ||item.with(|i|i.as_ref().and_then(|i|i.thumbnail_src.clone())))
                                 .duration(move ||item.with(|i|i.as_ref().and_then(|i|i.duration).unwrap_or_default())));
                         }
                         div().position(Position::Relative).width(pct(100.0)).aspect_ratio(1.4)
                             .child(picture(move ||item.with(|i|i.as_ref().and_then(|i|i.src.clone().or_else(||i.thumbnail_src.clone()))),
                                 move ||item.with(|i|i.as_ref().map(media_name).unwrap_or_default()))).into_element()
                     }))
                     .child(row(6.0)
                         .child(button(ButtonVariant::Ghost,ButtonSize::Sm).child(text("Previous")).on_click(move |_|viewer_move(false)))
                         .child(button(ButtonVariant::Ghost,ButtonSize::Sm).child(text("Next")).on_click(move |_|viewer_move(true)))
                         .child(button(ButtonVariant::Ghost,ButtonSize::Sm).child(text("Close")).on_click(move |_|open.set(false))))
             )).open(open))
     }).into_element()
}
