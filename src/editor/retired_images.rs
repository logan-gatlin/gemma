use super::{Editor, mesh};
use gpui::{Context, ImageId, RenderImage, Window};
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub(super) struct RetiredImages {
    images: HashMap<ImageId, Retired>,
    scheduled: bool,
    shown: bool,
}

struct Retired {
    image: Arc<RenderImage>,
    stage: Stage,
}

enum Stage {
    FlushUploads,
    WaitForSubmission,
    Release,
}

impl RetiredImages {
    pub fn retire(&mut self, image: Arc<RenderImage>) {
        self.images.insert(
            image.id,
            Retired {
                image,
                stage: Stage::FlushUploads,
            },
        );
    }

    fn advance(&mut self, mut release: impl FnMut(Arc<RenderImage>)) -> bool {
        let mut needs_present = false;
        self.images.retain(|_, entry| {
            if Arc::strong_count(&entry.image) > 1 {
                entry.stage = Stage::FlushUploads;
                return true;
            }
            entry.stage = match entry.stage {
                Stage::FlushUploads => Stage::WaitForSubmission,
                Stage::WaitForSubmission => Stage::Release,
                Stage::Release => {
                    release(entry.image.clone());
                    return false;
                }
            };
            needs_present = true;
            true
        });
        needs_present
    }
}

impl Editor {
    pub(super) fn schedule_image_cleanup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (images, evicted) = mesh::take_discarded();
        for image in images {
            self.retired_images.retire(image);
        }
        self.retired_images.shown |= evicted;
        if !self.retired_images.scheduled && !self.retired_images.images.is_empty() {
            self.retired_images.scheduled = true;
            cx.on_next_frame(window, Self::clean_images);
        }
    }

    fn clean_images(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let again = self.retired_images.advance(|image| {
            let _ = window.drop_image(image);
        });
        self.retired_images.scheduled = again;
        if std::mem::take(&mut self.retired_images.shown) {
            cx.notify();
        }
        if again {
            self.redraw(cx);
            cx.on_next_frame(window, Self::clean_images);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> Arc<RenderImage> {
        Arc::new(RenderImage::new(vec![image::Frame::new(
            image::RgbaImage::new(1, 1),
        )]))
    }

    #[test]
    fn retirement_covers_queued_uploads_and_in_flight_draws_per_image() {
        let mut retired = RetiredImages::default();
        let (a, b) = (image(), image());
        let ids = [a.id, b.id];
        retired.retire(a);
        assert!(retired.advance(|_| panic!("upload still queued")));
        retired.retire(b);
        assert!(retired.advance(|_| panic!("upload still in flight")));
        let mut dropped = Vec::new();
        assert!(retired.advance(|i| dropped.push(i.id)));
        assert_eq!(dropped, ids[..1]);
        assert!(!retired.advance(|i| dropped.push(i.id)));
        assert_eq!(dropped, ids);
        assert!(retired.images.is_empty());
    }

    #[test]
    fn reusing_an_image_cancels_its_previous_deadline() {
        let mut retired = RetiredImages::default();
        let img = image();
        let cache = Arc::downgrade(&img);
        retired.retire(img);
        assert!(retired.advance(|_| unreachable!()));
        assert!(retired.advance(|_| unreachable!()));
        let reused = cache.upgrade().unwrap();
        assert!(!retired.advance(|_| panic!("image is live again")));
        retired.retire(reused);
        assert!(retired.advance(|_| unreachable!()));
        retired.retire(cache.upgrade().unwrap());
        assert!(retired.advance(|_| panic!("second upload is still queued")));
        assert!(retired.advance(|_| panic!("second use is still in flight")));
        assert!(!retired.advance(drop));
        assert!(cache.upgrade().is_none());
    }
}
