use super::{palette::YELLOW, *};
use std::time::Duration;

const WIDTH: f32 = 420.;
const LIFT: f32 = 28.;
const MOMENT: Duration = Duration::from_millis(600);
const ASKS: &str = "This project comes from another computer. Starting it runs its code, which can reach your files and the network.";

fn meant(clicks: usize, seen: Option<Duration>) -> bool {
    clicks == 1 && seen.is_some_and(|seen| seen >= MOMENT)
}

impl Editor {
    pub(super) fn start_slip(
        &self,
        view: gpui::Size<Pixels>,
        cx: &Context<Self>,
    ) -> (&'static str, AnyElement) {
        let wide = WIDTH.min(view.width.as_f32() - 2. * LIFT);
        let start = careful_button("Start", YELLOW, cx, |this, e, _, cx| {
            let seen = this.offered.map(|since| since.elapsed());
            if meant(e.click_count, seen) {
                this.answer(cx);
            }
        });
        let slip = wide_slip(wide)
            .child(div().child(ASKS))
            .child(buttons().child(start));
        let seat = column().absolute().inset_0().items_center().justify_end();
        ("start", seat.pb(px(LIFT)).child(slip).into_any_element())
    }

    fn answer(&mut self, cx: &mut Context<Self>) {
        if crate::touch::guest() {
            return;
        }
        if let Some(path) = self.worker.answer() {
            self.open_file(path, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_takes_no_press_that_was_meant_for_something_else() {
        let soon = MOMENT - Duration::from_millis(1);
        assert!(!meant(1, None) && !meant(1, Some(soon)));
        assert!(!meant(2, Some(MOMENT)) && !meant(3, Some(MOMENT)));
        assert!(meant(1, Some(MOMENT)));
    }
}
