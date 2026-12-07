use gpui::{AnyView, App, AppContext, Context, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div, px};
use quickfiles_core::files::QuickItem;

use crate::components::{tooltip_box, unless_modal};
use crate::features::files::{format_date, format_size};
use crate::structs::ThemeExtension;

/// The full name of an item, with its size and dates.
pub struct ItemTooltip {
    entry: QuickItem,
}

impl Render for ItemTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        // The size of a folder is not the size of its content
        let size = (!self.entry.is_dir()).then(|| ("Size", format_size(self.entry.size)));
        let details = size.into_iter()
            .chain(self.entry.modified.map(|time| ("Modified", format_date(time))))
            .chain(self.entry.created.map(|time| ("Created", format_date(time))))
            .map(|(label, value)| div()
                .flex()
                .flex_row()
                .gap_2()
                .child(div().w(px(56.0)).text_color(theme.text_muted).child(label))
                .child(value)
            );
        tooltip_box(&theme)
            .flex()
            .flex_col()
            .gap_0p5()
            // Long names wrap instead of running out of the window
            .max_w(px(400.0))
            .child(div().font_weight(FontWeight::BOLD).child(self.entry.file_name().into_owned()))
            .children(details)
    }
}

/// The builder to pass to `.tooltip()`.
pub fn item_tooltip(entry: QuickItem) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| unless_modal(window, cx, |cx| cx.new(|_| ItemTooltip { entry: entry.clone() }).into())
}
