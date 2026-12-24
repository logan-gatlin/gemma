use super::*;
use crate::editor::{disk::Stamp, project_preview::bounded, view::pictures::Pictures};
use std::path::Path;

const LARGEST: u64 = 32 << 20;
const DARK: u32 = 0x0c1012;

pub(super) type Photos = Pictures<Stamp>;

fn load(path: &Path) -> Option<Vec<u8>> {
    bounded(path, LARGEST)
}

impl Editor {
    pub(in crate::editor::view) fn develop_photos(
        &mut self,
        wanted: &[Arc<Saved>],
        room: (u32, u32),
        cx: &mut Context<Self>,
    ) {
        let wanted: Vec<_> = wanted.iter().filter_map(|saved| saved.picture()).collect();
        let photos = &mut self.stash.photos;
        photos.develop(&wanted, room, load, Self::photo_arrived, cx);
        for image in std::mem::take(&mut photos.retired) {
            self.retired_images.retire(image);
        }
    }

    fn photo_arrived<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Photos {
        this.redraw(cx);
        &mut this.stash.photos
    }

    pub(in crate::editor::view) fn photo(&self, saved: &Saved, room: gpui::Size<Pixels>) -> Div {
        let file = saved.picture();
        let icon = file.is_none().then(|| {
            if saved.is_group() {
                let icon = symbol("group.svg", room.height * 0.4, instruments::IVORY);
                return Some(div().opacity(0.5).child(icon));
            }
            let icon = &self.worker.library.get(self.kinds().home(saved)?)?.icon;
            Some(div().child(image(icon).size(room.height * 0.5).opacity(0.5)))
        });
        let print = file.and_then(|(path, _)| self.stash.photos.get(&path));
        let picture = print.and_then(|(picture, _)| picture);
        let mat = picture.and_then(|picture| picture.mat).unwrap_or(DARK);
        let print = picture.map(|picture| {
            let (width, height) = (picture.extent.0 as f32, picture.extent.1 as f32);
            let scale = (f32::from(room.width) / width).min(f32::from(room.height) / height);
            image(&picture.image)
                .w(px(width * scale))
                .h(px(height * scale))
        });
        row()
            .flex_none()
            .justify_center()
            .overflow_hidden()
            .w(room.width)
            .h(room.height)
            .bg(rgb(mat))
            .children(icon.flatten())
            .children(print)
    }
}
