use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use crate::colors;
use crate::components::current_folder::CurrentFolder;
use crate::input::{self, InputState};

pub struct StatusBar {
    input_state: Entity<InputState>,
    cur_folder: Entity<CurrentFolder>,
}

impl StatusBar {
    pub fn new(cur_folder: Entity<CurrentFolder>, cx: &mut Context<Self>) -> Self {
        let input_state = input::input_state(cx);
        cx.observe(&input_state, |_, _, cx| cx.notify()).detach();
        cx.observe(&cur_folder, |_, _, cx| cx.notify()).detach();
        Self { input_state, cur_folder }
    }
}

impl Render for StatusBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cur_folder = self.cur_folder.read(cx);
        let item_count = cur_folder.item_count(cx).map(|count| match count {
            1 => "1 item".to_string(),
            count => format!("{count} items"),
        });
        let selection_count = Some(cur_folder.selection_count(cx))
            .filter(|count| *count > 0)
            .map(|count| format!("{count} selected"));

        div()
            .w_full()
            .flex()
            .flex_row()
            .justify_between()
            .border_t_1()
            .border_color(colors::BORDER_COLOR)
            .px_1()
            .child(format!("Keys: {}", self.input_state.read(cx).text()))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .children(selection_count)
                    .children(item_count)
            )
    }
}
