use gpui::{App, Entity, FocusHandle, Focusable, ParentElement, Render, Styled, Window, div, prelude::*};

use crate::components::current_folder::{CurrentFolder, current_folder_view};
use crate::components::preview::{Preview, preview_view};
use crate::components::parent_folder::{ParentFolder, parent_folder_view};
use crate::{components::breadcrumbs::breadcrumbs, structs::AppState};
use crate::features::tabs::TabExtension;

pub struct TabLayout {
    cur_folder_view: Entity<CurrentFolder>,
    parent_folder_view: Entity<ParentFolder>,
    preview_view: Entity<Preview>,
}

impl TabLayout {
    pub fn new(cx: &mut App) -> Self {
        let cur_folder_view = current_folder_view(cx);
        TabLayout {
            preview_view: preview_view(&cur_folder_view, cx),
            cur_folder_view,
            parent_folder_view: parent_folder_view(cx),
        }
    }
}

impl Focusable for TabLayout {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.cur_folder_view.read(cx).focus_handle(cx)
    }
}

impl Render for TabLayout {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.global::<AppState>();
        let path_opt = state.cur_tab(cx).read(cx).path();
        
        div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .when_some(path_opt, |el, path| {
                el
                    .child(breadcrumbs("crumbs", &path)
                        .on_crumb_clicked(|evt, _, app| {
                            app.change_cur_path(Some(evt.path));
                        })
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_grow(1.0)
                            .child(self.parent_folder_view.clone())
                            .child(self.cur_folder_view.clone())
                            .child(self.preview_view.clone())
                    )
            })
    }
}
