//! What component code sees at K4a (ADR-0026, ADR-0028 "What lands at
//! K4a"), from outside `gui`: a callback into a disposed owner answers
//! `None`, a send to a closed mailbox says `Closed`.

use gui::{Callback, Closed, Scope};

/// A callback whose owner was disposed does not run and gives `None` (it
/// once ran with no owner); a caller asking for a veto reads that as none.
#[test]
fn a_callback_into_a_disposed_owner_gives_none() {
    let scope = Scope::detached();
    let ran = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let r = std::rc::Rc::clone(&ran);
    let cb: Callback<u32, u32> = scope.run(|| {
        Callback::new(move |x: u32| {
            r.set(r.get().saturating_add(1));
            x.saturating_mul(2)
        })
    });
    assert_eq!(cb.call(3), Some(6));
    scope.dispose();
    assert_eq!(cb.call(3), None, "its owner is gone");
    assert_eq!(ran.get(), 1, "and it did not run");
    let vetoed = cb.call(0).is_some_and(|v| v == 0);
    assert!(!vetoed, "None is no veto");
}

/// Style construction accepts scalar sizes and the mapped sources used by components.
#[test]
fn style_setters_keep_scalar_and_bound_builder_inputs() {
    use gui::{Length, Style, Styled};

    let style = Style::default().width(177.0).height(|| 96.0).margin_end(-6.0);
    assert_eq!(style.width, Length::Px(177.0));
    assert_eq!(style.height, Length::Px(96.0));
    assert_eq!(style.margin_end, Some(Length::Px(-6.0)));
    let style = style.justify_content(gui::Justify::Center).motion(None);
    assert_eq!(style.justify_content, Some(gui::Justify::Center));
    assert!(style.motion.is_none());
}

/// A downstream picture can produce a typed data item and implement all the renderer hooks.
#[test]
fn a_picture_can_record_its_own_chunk_kind() {
    use gui::chunk::{
        ChunkCompute, ChunkDraw, ChunkKind, ChunkUpload, DataItem, DataOp, FrameInfo, Picture, PipelineBuilder,
    };
    use gui::scene::Item;

    #[derive(Debug, PartialEq)]
    struct Chart(u32);

    impl ChunkKind for Chart {
        type Params = u32;
        type State = usize;

        fn pipelines(_: &mut PipelineBuilder<'_>) -> Self {
            Self(0)
        }

        fn update(&self, ctx: &mut ChunkUpload<'_>, pages: &mut usize, _: &u32, _: &[DataOp]) {
            *pages = ctx.series(0).map_or(0, |series| series.pages.len());
        }

        fn compute(&self, _: &mut ChunkCompute<'_>, _: &usize, _: &u32, _: &FrameInfo) {}

        fn draw(&self, _: &mut ChunkDraw<'_>, _: &usize, _: &u32, _: &FrameInfo) {}
    }

    impl Picture for Chart {
        fn draw(&self, area: gui::Bounds, _: f32, key: u64, out: &mut Vec<Item>) {
            out.push(Item::Data(
                DataItem::new::<Self>(key, area, area, &self.0, Vec::new()).into(),
            ));
        }
    }

    gui::chunk::register::<Chart>();
    let mut items = Vec::new();
    let area = gui::Bounds {
        width: 80.0,
        height: 32.0,
        ..Default::default()
    };
    Picture::draw(&Chart(17), area, 1.0, 23, &mut items);
    let recorded = match items.as_slice() {
        [Item::Data(data)] => Some((data.key, data.region, data.params_as::<Chart>())),
        _ => None,
    };
    assert_eq!(recorded, Some((23, area, Some(17))));
}

/// A send to a mailbox whose scope ended says so.
#[test]
fn a_send_to_a_closed_mailbox_says_closed() {
    let scope = Scope::detached();
    let sender = scope.run(|| gui::mailbox(|_: u32| {}));
    assert_eq!(sender.send(1), Ok(()));
    scope.dispose();
    let result: Result<(), Closed> = sender.send(2);
    assert!(result.is_err());
}
