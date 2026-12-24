use super::*;
use crate::editor::{project_preview::bounded, view::files};
use files::{Picture, picture};
use std::path::PathBuf;

const AT_ONCE: usize = 4;
const KEPT: usize = 200;
const LARGEST: u64 = 32 << 20;
const DARK: u32 = 0x0c1012;

type Extent = (u32, u32);

struct Print {
    of: Arc<Variant>,
    room: Extent,
    picture: Option<Picture>,
}

#[derive(Default)]
pub(super) struct Photos {
    prints: HashMap<PathBuf, Print>,
    coming: HashMap<PathBuf, Task<()>>,
}

impl Photos {
    fn put(&mut self, print: Print) -> Option<Picture> {
        self.coming.remove(&print.of.path);
        let old = self.prints.insert(print.of.path.clone(), print);
        old.and_then(|old| old.picture)
    }

    fn forget(&mut self, wanted: &[Arc<Variant>]) -> Vec<Picture> {
        if self.prints.len() <= KEPT + wanted.len() {
            return vec![];
        }
        let near: HashSet<_> = wanted.iter().map(|variant| &variant.path).collect();
        let far = self.prints.extract_if(|path, _| !near.contains(path));
        far.filter_map(|(_, print)| print.picture).collect()
    }
}

impl Editor {
    pub(in crate::editor::view) fn develop_photos(
        &mut self,
        wanted: &[Arc<Variant>],
        room: Extent,
        cx: &mut Context<Self>,
    ) {
        for picture in self.variants.photos.forget(wanted) {
            self.retired_images.retire(picture.image);
        }
        for variant in wanted {
            let photos = &mut self.variants.photos;
            if photos.coming.len() >= AT_ONCE {
                return;
            }
            let known = photos.prints.get(&variant.path);
            if known.is_some_and(|print| Arc::ptr_eq(&print.of, variant) && print.room == room)
                || photos.coming.contains_key(&variant.path)
            {
                continue;
            }
            let file = variant.picture();
            let made =
                cx.background_spawn(async move { picture(&bounded(&file?, LARGEST)?, room) });
            let of = variant.clone();
            let task = cx.spawn(async move |this, cx| {
                let picture = made.await;
                let _ = this.update(cx, |this, cx| {
                    let print = Print { of, room, picture };
                    if let Some(old) = this.variants.photos.put(print) {
                        this.retired_images.retire(old.image);
                    }
                    this.redraw(cx);
                });
            });
            photos.coming.insert(variant.path.clone(), task);
        }
    }

    pub(in crate::editor::view) fn photo(
        &self,
        variant: &Variant,
        room: gpui::Size<Pixels>,
    ) -> Div {
        let icon = variant.picture().is_none().then(|| {
            let kind = self.kinds().home(variant)?;
            let icon = self.worker.library.get(kind)?.icon.clone();
            Some(image(&icon).size(room.height * 0.5).opacity(0.5))
        });
        let print = self.variants.photos.prints.get(&variant.path);
        let picture = print.and_then(|print| print.picture.as_ref());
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
