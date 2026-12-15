use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use gpui::{App, Entity, EventEmitter, FontWeight, ObjectFit, Render, RenderImage, Subscription, Task, UniformListScrollHandle, Window, div, img, prelude::*, px};
use image::{Frame, RgbaImage};
use crate::structs::ThemeExtension;
use crate::daemon;
use crate::components::current_folder::{CurrentFolder, SelectedItemChanged};
use crate::components::spinner;
use crate::components::item_list::{item_list, set_scroll_offset};
use quickfiles_core::files::{QuickItem, Thumbnail, ThumbnailError};
use crate::features::files::sort_items;
use crate::features::transfer::{ItemsDropped, receive_drops};
use crate::structs::{FolderContent, FolderPanel, ShownFolder, ShownFolderEvent, StateExtension, TabData, TabEvent};

/// How long an item must stay selected before its thumbnail is asked for,
/// so that moving quickly through the items asks for none of them.
const THUMBNAIL_DELAY: Duration = Duration::from_millis(120);

/// Preview of the selected item: the children of a folder, or the
/// thumbnail of an image.
pub struct Preview {
    folder: ShownFolder,
    // Sorted copy of the folder's items, rebuilt when it or the order changes
    items: Entity<Vec<QuickItem>>,
    scroll_handle: UniformListScrollHandle,
    tab: Entity<TabData>,
    tab_sub: Subscription,
    thumbnail: Option<Result<Arc<RenderImage>, ThumbnailError>>,
    // Replaced when another item is selected: dropping it cancels the request and ignores its answer
    thumbnail_task: Option<Task<()>>,
}

impl EventEmitter<ItemsDropped> for Preview {}

impl Preview {
    pub fn new(tab: Entity<TabData>, cur_folder: &Entity<CurrentFolder>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(cur_folder, |this: &mut Preview, _, evt: &SelectedItemChanged, cx| {
            this.show(evt.0.clone(), cx);
        }).detach();
        let clipboard = cx.state().clipboard.clone();
        cx.observe(&clipboard, |_, _, cx| cx.notify()).detach();
        let show_hidden = cx.state().show_hidden.clone();
        cx.observe(&show_hidden, |this, _, cx| this.rebuild_items(cx)).detach();
        cx.on_release(|this, cx| this.clear_thumbnail(cx)).detach();

        let mut view = Self {
            folder: ShownFolder::default(),
            items: cx.new(|_| vec![]),
            scroll_handle: UniformListScrollHandle::new(),
            tab_sub: cx.subscribe(&tab, Self::on_tab_event),
            tab,
            thumbnail: None,
            thumbnail_task: None,
        };
        // The current folder may have selected its item already: show it now
        let selected = cur_folder.read(cx).selected_item(cx);
        view.show(selected, cx);
        view
    }

    pub fn set_tab(&mut self, tab: Entity<TabData>, cx: &mut Context<Self>) {
        self.tab = tab;
        self.tab_sub = cx.subscribe(&self.tab, Self::on_tab_event);
        self.rebuild_items(cx);
    }

    fn on_tab_event(&mut self, _: Entity<TabData>, evt: &TabEvent, cx: &mut Context<Self>) {
        if *evt == TabEvent::SortChanged {
            self.rebuild_items(cx);
        }
    }

    /// Shows the content of `item` if it is a folder, or its thumbnail if it is an image.
    pub fn show(&mut self, item: Option<QuickItem>, cx: &mut Context<Self>) {
        self.clear_thumbnail(cx);
        let file = item.as_ref().filter(|item| !item.is_dir()).map(|item| item.path.clone());
        self.thumbnail_task = file.map(|path| cx.spawn(async move |this, cx| {
            cx.background_executor().timer(THUMBNAIL_DELAY).await;
            let thumbnail = daemon::thumbnail(path, cx).await.and_then(render_image);
            let _ = this.update(cx, |this, cx| {
                this.thumbnail = Some(thumbnail);
                cx.notify();
            });
        }));
        let folder = item.filter(QuickItem::is_dir).map(|item| item.path);
        ShownFolder::show(self, folder, false, cx);
    }

    fn clear_thumbnail(&mut self, cx: &mut App) {
        if let Some(Ok(image)) = self.thumbnail.take() {
            // The windows keep every image they drew until told to drop it. Deferred,
            // because the window that is updating now would be skipped
            cx.defer(move |cx| cx.drop_image(image, None));
        }
    }

    fn rebuild_items(&mut self, cx: &mut Context<Self>) {
        let mut sorted = self.folder.folder()
            .map(|folder| folder.read(cx).items().to_vec())
            .unwrap_or_default();
        if !*cx.state().show_hidden.read(cx) {
            sorted.retain(|item| !item.hidden);
        }
        sort_items(&mut sorted, &self.tab.read(cx).sort());
        self.items.update(cx, |items, _| *items = sorted);
        cx.notify();
    }
}

impl FolderPanel for Preview {
    fn shown_folder(&mut self) -> &mut ShownFolder {
        &mut self.folder
    }

    fn on_shown_folder_event(&mut self, event: ShownFolderEvent, cx: &mut Context<Self>) {
        if let ShownFolderEvent::Replaced = event {
            set_scroll_offset(&self.scroll_handle, px(0.0));
        }
        self.rebuild_items(cx);
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let panel = div()
            .flex()
            .flex_col()
            .flex_grow(2.0)
            .flex_basis(px(0.0))
            // Otherwise the panel would grow to fit an image larger than its share
            .min_w_0()
            .min_h_0();

        match &self.thumbnail {
            // Most files are not images: they just have no preview
            Some(Err(ThumbnailError::UnsupportedFormat)) | None => {}
            Some(Err(error)) => return panel.child(
                div()
                    .bg(theme.marker_background)
                    .child(error.to_string())
            ),
            Some(Ok(image)) => return panel.child(
                img(image.clone())
                    .w_full()
                    .flex_grow_1()
                    .min_h_0()
                    .object_fit(ObjectFit::Contain)
            ),
        }

        match self.folder.folder() {
            None => panel,
            Some(folder) => {
                let folder = folder.read(cx);
                if let Some(error) = folder.error() {
                    return panel.child(
                        div()
                            .bg(theme.marker_background)
                            .child(error.to_string())
                    );
                }
                let is_loading = matches!(folder.content(), FolderContent::Loading);
                // Hidden items leave a loaded folder empty too
                let is_empty = matches!(folder.content(), FolderContent::Loaded(_)) && self.items.read(cx).is_empty();
                let selection = self.tab.read(cx).selection().clone();
                let destination = folder.path().to_path_buf();

                receive_drops(panel, cx.listener(move |_, paths: &[PathBuf], window, cx| {
                    cx.emit(ItemsDropped::new(paths.to_vec(), destination.clone(), window));
                }))
                .when(is_loading, |el| el.child(spinner("preview_loading")))
                .when(is_empty, |el| el.child(
                    div().font_weight(FontWeight::BOLD).child("Empty")
                ))
                .child(
                    item_list("preview_files", self.items.clone())
                        .selection(selection)
                        .clipboard(cx.state().clipboard.read(cx).clone())
                        .track_scroll(&self.scroll_handle)
                )
            }
        }
    }
}

/// The thumbnail as GPUI draws it, with its pixels in BGRA.
fn render_image(thumbnail: Thumbnail) -> Result<Arc<RenderImage>, ThumbnailError> {
    let Thumbnail { width, height, mut rgba } = thumbnail;
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| ThumbnailError::InvalidImage("fewer pixels than its size".to_string()))?;
    Ok(Arc::new(RenderImage::new([Frame::new(buffer)])))
}
