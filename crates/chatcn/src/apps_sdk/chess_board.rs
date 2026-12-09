//! An orthodox chess board with a legal move picker and history cursor.
use super::b31_parts::{AppWidgetStatus, list, shell, stroke, unit_action};
use super::chess_board_rules::{Kind, Move, Position as ChessPosition, Side, name, xy};
use super::widget_skeletons::{action, column, heading, row, status};
use gui::prelude::*;
use gui::{Computed, Element, FocusHandle, NamedKey, Signal};
use std::rc::Rc;

/// The usual starting position.
pub const CHESS_START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
/// The orientation of the square grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChessOrientation {
    /// White's home rank is at the bottom.
    #[default]
    White,
    /// Black's home rank is at the bottom.
    Black,
}
/// Who the viewer can play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChessPlayer {
    /// The white side.
    White,
    /// The black side.
    Black,
    /// Either side to move.
    #[default]
    Both,
    /// Read-only board.
    None,
}
/// A legal move and the resulting complete UCI record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChessMove {
    /// UCI notation.
    pub uci: String,
    /// Standard algebraic notation.
    pub san: String,
    /// The resulting sequence in UCI.
    pub moves: Vec<String>,
}
/// Starting position, controlled UCI moves and play settings.
#[derive(Clone)]
#[non_exhaustive]
pub struct ChessBoardProps {
    /// Title.
    pub title: String,
    /// Meta.
    pub meta: Vec<String>,
    /// Fen.
    pub fen: gui::value::Value<String>,
    /// Moves.
    pub moves: gui::Bind<Vec<String>>,
    /// On move.
    pub on_move: Option<gui::Callback<ChessMove>>,
    /// Orientation.
    pub orientation: gui::value::Value<ChessOrientation>,
    /// Player.
    pub player: gui::value::Value<ChessPlayer>,
    /// Suggestion.
    pub suggestion: gui::value::Value<Option<String>>,
    /// Loading.
    pub loading: gui::value::Value<bool>,
    /// Error.
    pub error: gui::value::Value<bool>,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// On expand.
    pub on_expand: Option<gui::Callback<()>>,
    /// Error label.
    pub error_label: String,
}
impl Default for ChessBoardProps {
    fn default() -> Self {
        Self {
            title: "Chess".to_owned(),
            meta: Default::default(),
            fen: gui::value::Value::Fixed(CHESS_START_FEN.to_owned()),
            moves: Default::default(),
            on_move: None,
            orientation: gui::value::Value::Fixed(ChessOrientation::White),
            player: gui::value::Value::Fixed(ChessPlayer::Both),
            suggestion: gui::value::Value::Fixed(None),
            loading: gui::value::Value::Fixed(false),
            error: gui::value::Value::Fixed(false),
            disabled: gui::value::Value::Fixed(false),
            on_retry: None,
            on_expand: None,
            error_label: "Chess position could not load.".to_owned(),
        }
    }
}
impl ChessBoardProps {
    setters!(title: String, meta: Vec<String>, error_label: String);
    /// Set the fen.
    pub fn fen<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.fen = v.into_value();
        self
    }
    /// Set the controlled or default moves.
    pub fn moves(mut self, v: impl Into<gui::Bind<Vec<String>>>) -> Self {
        self.moves = v.into();
        self
    }
    /// Set the on move callback.
    pub fn on_move(mut self, f: impl Fn(ChessMove) + 'static) -> Self {
        self.on_move = Some(gui::Callback::new(f));
        self
    }
    /// Set the orientation.
    pub fn orientation<M>(mut self, v: impl gui::value::IntoValue<ChessOrientation, M>) -> Self {
        self.orientation = v.into_value();
        self
    }
    /// Set the player.
    pub fn player<M>(mut self, v: impl gui::value::IntoValue<ChessPlayer, M>) -> Self {
        self.player = v.into_value();
        self
    }
    /// Set the suggestion.
    pub fn suggestion<M>(mut self, v: impl gui::value::IntoValue<Option<String>, M>) -> Self {
        self.suggestion = v.into_value();
        self
    }
    /// Set the loading.
    pub fn loading<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.loading = v.into_value();
        self
    }
    /// Set the error.
    pub fn error<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.error = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
    /// Set the on expand callback.
    pub fn on_expand(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_expand = Some(gui::Callback::new(f));
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Record {
    positions: Vec<ChessPosition>,
    notation: Vec<(usize, String)>,
    bad_move: Option<String>,
}
fn record(fen: &str, moves: &[String]) -> Record {
    let Some(mut position) = ChessPosition::fen(fen) else {
        return Record::default();
    };
    let mut record = Record {
        positions: vec![position.clone()],
        ..Record::default()
    };
    for (index, uci) in moves.iter().enumerate() {
        if let Some(m) = Move::parse(uci)
            && let Some(next) = position.legal(m)
        {
            let san = position.san(m, &next);
            position = next;
            record.positions.push(position.clone());
            record.notation.push((index.saturating_add(1), san));
        } else {
            record.bad_move = Some(uci.clone());
            break;
        }
    }
    record
}
/// Build the native board.
pub fn chess_board(props: ChessBoardProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let moves = gui::use_model(p.moves);
        let history = Computed::new(move || record(&crate::read(&p.fen), &moves.get().unwrap_or_default()));
        let viewing = Signal::new(None::<usize>);
        let selected = Signal::new(None::<u8>);
        let focused = Signal::new(4_u8);
        let promotion = Signal::new(None::<(u8, u8)>);
        let flipped = Signal::new(false);
        let alert = Signal::new(None::<String>);
        let current = Computed::new(move || {
            history.with(|history| {
                viewing
                    .get()
                    .and_then(|index| history.positions.get(index))
                    .or_else(|| history.positions.last())
                    .cloned()
            })
        });
        let _reset = gui::watch(
            move || history.get(),
            move |_, _| {
                selected.set(None);
                promotion.set(None);
                viewing.set(None);
            },
        );
        let direction =
            Computed::new(move || (crate::read(&p.orientation) == ChessOrientation::Black) != flipped.get());
        let stage = Computed::new(move || {
            if crate::read(&p.loading) {
                AppWidgetStatus::Loading
            } else if crate::read(&p.error) || history.with(|history| history.positions.is_empty()) {
                AppWidgetStatus::Error
            } else {
                AppWidgetStatus::Ready
            }
        });
        let open = Computed::new(move || {
            !crate::read(&p.disabled)
                && stage.get() == AppWidgetStatus::Ready
                && viewing.get().is_none()
                && history.with(|history| history.bad_move.is_none())
                && current.with(|position| {
                    position.as_ref().is_some_and(|position| match crate::read(&p.player) {
                        ChessPlayer::White => position.turn == Side::White,
                        ChessPlayer::Black => position.turn == Side::Black,
                        ChessPlayer::Both => true,
                        ChessPlayer::None => false,
                    })
                })
        });
        let suggestion = Computed::new(move || {
            crate::read(&p.suggestion).as_deref().and_then(Move::parse).filter(|m| {
                viewing.get().is_none()
                    && current.with(|position| position.as_ref().is_some_and(|pos| pos.legal(*m).is_some()))
            })
        });
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        let notify = p.on_move;
        let make = Rc::new(move |m: Move| {
            if !open.get_untracked() {
                return;
            }
            let Some(position) = current.get_untracked() else {
                return;
            };
            if let Some(next) = position.legal(m) {
                let san = position.san(m, &next);
                let uci = m.uci();
                let mut record = moves.get_untracked().unwrap_or_default();
                record.push(uci.clone());
                selected.set(None);
                promotion.set(None);
                alert.set(None);
                guard.run(|| {
                    moves.set(record.clone());
                    if let Some(notify) = &notify {
                        notify.call(ChessMove {
                            uci,
                            san,
                            moves: record,
                        });
                    }
                });
            } else {
                alert.set(Some("That move is not legal".to_owned()));
            }
        });
        let execute = make.clone();
        let pick = Rc::new(move |to: u8| {
            if !open.get_untracked() {
                return;
            }
            let Some(position) = current.get_untracked() else {
                return;
            };
            if position.at(to).is_some_and(|piece| piece.side == position.turn) {
                selected.set(if selected.get_untracked() == Some(to) {
                    None
                } else {
                    Some(to)
                });
                return;
            }
            if let Some(from) = selected.get_untracked() {
                let needs = position
                    .at(from)
                    .is_some_and(|p| p.kind == Kind::Pawn && matches!(xy(to).1, 0 | 7));
                if needs
                    && position
                        .legal(Move {
                            from,
                            to,
                            promote: Some(Kind::Queen),
                        })
                        .is_some()
                {
                    promotion.set(Some((from, to)));
                } else {
                    execute(Move {
                        from,
                        to,
                        promote: None,
                    });
                }
            }
        });
        let foci: Rc<[_]> = (0..64).map(|_| FocusHandle::new()).collect();
        let c = crate::use_chatcn();
        let measured = Signal::new(288.0_f32);
        let board = column()
            .gap(0.0)
            .role(gui::Role::Grid)
            .aria_label("Chess board")
            .width(pct(100.0))
            .max_width(440.0)
            .position(Position::Relative)
            .on_measured(move |gui::Placed { bounds, .. }| measured.set(bounds.width))
            .children(
                (0_u8..8)
                    .map(|r| {
                        row().gap(0.0).flex_wrap(false).role(gui::Role::Row).children(
                            (0_u8..8)
                                .filter_map(|file| {
                                    let index = r.saturating_mul(8).saturating_add(file);
                                    let f = *foci.get(usize::from(index))?;
                                    let foci = foci.clone();
                                    let square = move || {
                                        if direction.get() {
                                            r.saturating_mul(8).saturating_add(7_u8.saturating_sub(file))
                                        } else {
                                            7_u8.saturating_sub(r).saturating_mul(8).saturating_add(file)
                                        }
                                    };
                                    let click = pick.clone();
                                    let key = pick.clone();
                                    let spoke = move || {
                                        let name = name(square());
                                        current
                                            .with(|position| position.as_ref().and_then(|p| p.at(square())))
                                            .map_or_else(
                                                || format!("{name}, empty"),
                                                |man| format!("{name}, {} {}", man.side.label(), man.kind.label()),
                                            )
                                    };
                                    let cell = gui::div()
                                        .named("chess-square")
                                        .role(gui::Role::Cell)
                                        .focusable()
                                        .track_focus(f)
                                        .tab_stop(move || focused.get() == index)
                                        .aria_label(move || Some(spoke()))
                                        .aria_selected(move || Some(selected.get() == Some(square())))
                                        .width(pct(12.5))
                                        .height(move || measured.get() / 8.0)
                                        .background(move || {
                                            if selected.get() == Some(square()) {
                                                c.get().primary.opacity(0.35)
                                            } else if r.saturating_add(file) % 2 == 0 {
                                                c.get().card
                                            } else {
                                                c.get().inset
                                            }
                                        })
                                        .with_interaction(|node, i| {
                                            node.ring(move || {
                                                i.focus_visible().then(|| Ring::new(2.0, c.get().primary))
                                            })
                                        })
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Center)
                                        .child(
                                            gui::text_bound(move || {
                                                current
                                                    .with(|pos| pos.as_ref().and_then(|p| p.at(square())))
                                                    .map_or_else(String::new, |man| man.glyph().to_owned())
                                            })
                                            .text_size(move || measured.get() / 13.0)
                                            .aria_hidden(true),
                                        )
                                        .on_click(move |_| {
                                            focused.set(index);
                                            click(square());
                                        })
                                        .on_key_down(move |event| {
                                            if event.is(NamedKey::Escape) {
                                                selected.set(None);
                                                promotion.set(None);
                                                return true;
                                            }
                                            if event.is(NamedKey::Enter) || event.is(NamedKey::Space) {
                                                key(square());
                                                return true;
                                            }
                                            let next = if event.is(NamedKey::ArrowLeft) {
                                                if file > 0 { index.saturating_sub(1) } else { index }
                                            } else if event.is(NamedKey::ArrowRight) {
                                                if file < 7 { index.saturating_add(1) } else { index }
                                            } else if event.is(NamedKey::ArrowUp) {
                                                if r > 0 { index.saturating_sub(8) } else { index }
                                            } else if event.is(NamedKey::ArrowDown) {
                                                if r < 7 { index.saturating_add(8) } else { index }
                                            } else if event.is(NamedKey::Home) {
                                                r.saturating_mul(8)
                                            } else if event.is(NamedKey::End) {
                                                r.saturating_mul(8).saturating_add(7)
                                            } else {
                                                return false;
                                            };
                                            focused.set(next);
                                            if let Some(f) = foci.get(usize::from(next)) {
                                                f.focus();
                                            }
                                            true
                                        });
                                    Some(cell)
                                })
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
            .child(gui::component::dynamic_view(
                move || {
                    (
                        suggestion.get(),
                        direction.get(),
                        measured.get().to_bits(),
                        c.get().primary.to_rgba8(),
                    )
                },
                move |(m, reversed, width, _)| {
                    let width = f32::from_bits(*width);
                    let figures = m
                        .and_then(|m| {
                            let point = |at| {
                                let (x, y) = xy(at);
                                let (x, y) = if *reversed {
                                    (7_i8.saturating_sub(x), y)
                                } else {
                                    (x, 7_i8.saturating_sub(y))
                                };
                                ((f32::from(x) + 0.5) * width / 8.0, (f32::from(y) + 0.5) * width / 8.0)
                            };
                            let a = point(m.from);
                            let b = point(m.to);
                            let dx = b.0 - a.0;
                            let dy = b.1 - a.1;
                            let l = dx.hypot(dy).max(1.0);
                            let (ux, uy) = (dx / l, dy / l);
                            stroke(
                                &[
                                    a,
                                    b,
                                    (b.0 - 12.0 * ux - 6.0 * uy, b.1 - 12.0 * uy + 6.0 * ux),
                                    b,
                                    (b.0 - 12.0 * ux + 6.0 * uy, b.1 - 12.0 * uy - 6.0 * ux),
                                ],
                                c.get().primary.opacity(0.8),
                                3.0,
                            )
                        })
                        .into_iter()
                        .collect();
                    gui::div()
                        .position(Position::Absolute)
                        .inset(0.0)
                        .pass_through()
                        .role(gui::Role::Image)
                        .aria_label(m.as_ref().map(|m| format!("Suggested {}", m.uci())))
                        .child(
                            gui::figures(figures)
                                .width(pct(100.0))
                                .height(pct(100.0))
                                .pass_through(),
                        )
                },
            ));
        let promotion_make = make.clone();
        let promote = gui::component::show(
            move || promotion.get().is_some(),
            move || {
                row().role(gui::Role::Group).aria_label("Promote pawn").children(
                    [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight].map(|kind| {
                        let make = promotion_make.clone();
                        action(
                            "chess-promote",
                            move || kind.label().to_owned(),
                            move || {
                                if let Some((from, to)) = promotion.get_untracked() {
                                    make(Move {
                                        from,
                                        to,
                                        promote: Some(kind),
                                    });
                                }
                            },
                        )
                    }),
                )
            },
        );
        let shown = Computed::new(move || history.with(|history| history.notation.clone()));
        let history_list = list(
            shown,
            |(index, _)| index.to_string(),
            30.0,
            140.0,
            move |entry| {
                action(
                    "chess-history",
                    move || {
                        entry.with(|entry| {
                            entry
                                .as_ref()
                                .map_or_else(String::new, |(i, san)| format!("{i}. {san}"))
                        })
                    },
                    move || {
                        if let Some((index, _)) = entry.get_untracked() {
                            viewing.set(Some(index));
                            selected.set(None);
                        }
                    },
                )
            },
        );
        let game = Computed::new(move || {
            current.with(|pos| {
                pos.as_ref().map_or_else(String::new, |pos| {
                    let side = pos.turn.label();
                    let check = pos.check(pos.turn);
                    if !pos.has_moves() {
                        if check {
                            format!("Checkmate · {} wins", pos.turn.other().label())
                        } else {
                            "Stalemate".to_owned()
                        }
                    } else if check {
                        format!("{side} to move · check")
                    } else {
                        format!("{side} to move")
                    }
                })
            })
        });
        let play = make;
        let mut body = column()
            .child(heading(move || p.title.clone()))
            .children(p.meta.into_iter().map(gui::text))
            .child(status("chess-state", move || Some(game.get())))
            .child(board)
            .child(promote)
            .child(status("chess-notice", move || {
                alert
                    .get()
                    .or_else(|| history.with(|h| h.bad_move.as_ref().map(|m| format!("Invalid move in history: {m}"))))
            }))
            .child(
                row()
                    .child(
                        action(
                            "chess-play-suggestion",
                            move || {
                                suggestion.get().map_or_else(
                                    || "Play suggestion".to_owned(),
                                    |m| {
                                        current
                                            .with(|pos| {
                                                pos.as_ref().and_then(|pos| {
                                                    pos.legal(m).map(|next| format!("Play {}", pos.san(m, &next)))
                                                })
                                            })
                                            .unwrap_or_else(|| "Play suggestion".to_owned())
                                    },
                                )
                            },
                            move || {
                                if let Some(m) = suggestion.get_untracked() {
                                    play(m);
                                }
                            },
                        )
                        .disabled(move || !open.get() || suggestion.get().is_none()),
                    )
                    .child(action(
                        "chess-flip",
                        || "Flip board".to_owned(),
                        move || flipped.set(!flipped.get_untracked()),
                    ))
                    .child(
                        action("chess-latest", || "Latest move".to_owned(), move || viewing.set(None))
                            .disabled(move || viewing.get().is_none()),
                    ),
            )
            .child(history_list);
        if p.on_expand.is_some() {
            body = body.child(unit_action("chess-expand", "Expand", p.on_expand));
        }
        shell(
            "chess-board",
            move || stage.get(),
            move || p.error_label.clone(),
            p.on_retry,
            body,
        )
    })
    .into_element()
}
