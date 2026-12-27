use super::*;
use crate::editor::{
    stash::{Setup, Stamps, picture},
    view::pictures::{self, Likeness, Pictures},
};
use std::path::Path;

const DARK: u32 = 0x0c1012;

pub(super) type Photos = Pictures<Stamps, Glimpse>;

fn load(folder: &Path, _: &Stamps, faces: &Faces, room: (u32, u32)) -> Option<Likeness<Glimpse>> {
    if let Some(picture) = picture(folder).and_then(|png| pictures::picture(png, room)) {
        return Some(Likeness::Picture(picture));
    }
    let setup = Setup::read(folder).ok().filter(|_| faces.known())?;
    let map = Glimpse::of(setup.workspace, faces)?;
    Some(Likeness::Drawn(Arc::new(map)))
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
        let mat = likeness.and_then(Likeness::mat).unwrap_or(DARK);
        let print = likeness.map(|likeness| match likeness {
            Likeness::Drawn(map) => map.show().size_full().into_any_element(),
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
