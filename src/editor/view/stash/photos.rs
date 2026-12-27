use super::*;
use crate::editor::{
    stash::Stamps,
    view::{
        palette::GROUND,
        pictures::{self, Likeness, Pictures},
        sketch,
    },
};
use std::path::Path;

const DARK: u32 = 0x0c1012;

pub(super) type Photos = Pictures<Stamps>;

fn load(folder: &Path, _: &Stamps, faces: &Faces, room: (u32, u32)) -> Option<Likeness> {
    pictures::group(folder, faces, room)
}

impl Editor {
    pub(in crate::editor::view) fn develop_photos(
        &mut self,
        wanted: &[Arc<Saved>],
        room: (u32, u32),
        cx: &mut Context<Self>,
    ) {
        let wanted = wanted.iter();
        let wanted = wanted.map(|saved| (saved.path.clone(), saved.stamps.clone(), room));
        let wanted: Vec<_> = wanted.collect();
        let photos = &mut self.stash.photos;
        photos.develop(&wanted, &self.faces, load, Self::photo_arrived, cx);
    }

    fn photo_arrived<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Photos {
        this.redraw(cx);
        &mut this.stash.photos
    }

    pub(in crate::editor::view) fn photo(&self, saved: &Saved, room: gpui::Size<Pixels>) -> Div {
        let print = self.stash.photos.get(&saved.path);
        let likeness = print.and_then(|(likeness, _)| likeness);
        let mat = match likeness {
            Some(Likeness::Picture(picture)) => picture.mat.unwrap_or(DARK),
            _ => GROUND,
        };
        let print = likeness.map(|likeness| match likeness {
            Likeness::Drawn(plan) => sketch::show(plan).size_full().into_any_element(),
            Likeness::Picture(picture) => {
                let (width, height) = (picture.extent.0 as f32, picture.extent.1 as f32);
                let scale = (f32::from(room.width) / width).min(f32::from(room.height) / height);
                image(&picture.image)
                    .w(px(width * scale))
                    .h(px(height * scale))
                    .rounded(px(3.))
                    .into_any_element()
            }
        });
        row()
            .flex_none()
            .justify_center()
            .overflow_hidden()
            .w(room.width)
            .h(room.height)
            .bg(rgb(mat))
            .children(print)
    }
}
