//! Searchable Emoji & Kaomoji picker inspired by Solis. Clicking any item copies it immediately.
use crate::state::*;
use crate::ui::*;
use wind_cast_core::emoji::{filter, EMOJIS, KAOMOJI};
use wind_cast_core::i18n::tr;
use wind_cast_core::Rect;

pub const W: f32 = 380.0;
pub const H: f32 = 408.0;

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(16.0, 14.0);

    let mut head = a.cut_top(34.0);
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Close"), Act::Close);
    let tabs = [
        ("Emoji".into(), st.emoji_tab == 0, Act::EmojiTab(0)),
        ("Kaomoji".into(), st.emoji_tab == 1, Act::EmojiTab(1)),
    ];
    ui.segments(head.cut_left(190.0).center(190.0, 30.0), &tabs);

    a.cut_top(10.0);
    ui.field(a.cut_top(34.0), Field::Emoji, "Filter emoji or mood…", Some(g::SEARCH), 13.0);
    a.cut_top(10.0);

    let q = st.draft(Field::Emoji);
    let list = if st.emoji_tab == 0 { filter(EMOJIS, q) } else { filter(KAOMOJI, q) };
    if list.is_empty() {
        ui.center("No matches", a, 12.5, 400, c.faint);
        return;
    }

    if st.emoji_tab == 0 {
        draw_emoji_grid(ui, a, &list);
    } else {
        draw_kaomoji_grid(ui, a, &list);
    }
}

fn draw_emoji_grid(ui: &mut Ui, mut a: Rect, list: &[&'static str]) {
    let c = ui.c;
    const COLS: usize = 7;
    for chunk in list.chunks(COLS).take(6) {
        let cells = a.cut_top(46.0).columns(COLS, 5.0);
        for (r, item) in cells.into_iter().zip(chunk) {
            ui.p.fill(r, 10.0, c.card);
            ui.center(item, r, 21.0, 400, c.text);
            ui.spot(r, item, 10.0, Act::Copy((*item).to_string()));
        }
        a.cut_top(5.0);
    }
}

fn draw_kaomoji_grid(ui: &mut Ui, mut a: Rect, list: &[&'static str]) {
    let c = ui.c;
    const COLS: usize = 2;
    for chunk in list.chunks(COLS).take(6) {
        let cells = a.cut_top(44.0).columns(COLS, 8.0);
        for (r, item) in cells.into_iter().zip(chunk) {
            ui.p.fill(r, 10.0, c.card);
            ui.p.stroke(r, 10.0, 1.0, c.line);
            ui.center(item, r, 13.0, 500, c.text);
            ui.spot(r, item, 10.0, Act::Copy((*item).to_string()));
        }
        a.cut_top(6.0);
    }
}
