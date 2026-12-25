use super::*;
use crate::fonts;

pub(in crate::editor) struct Typography {
    system: std::rc::Rc<gpui::WindowTextSystem>,
    style: gpui::TextStyle,
}

impl Typography {
    pub fn new(window: &Window) -> Self {
        let mut style = window.text_style();
        style.font_family = fonts::TEXT.into();
        Self {
            system: window.text_system().clone(),
            style,
        }
    }

    pub fn width(&self, text: &str, role: Type) -> Pixels {
        use gpui::FontWeight;
        let mut font = self.style.font();
        let size = match role {
            Type::Title => {
                font.family = fonts::TITLE.into();
                font.weight = FontWeight::BOLD;
                16.
            }
            Type::Port => {
                font.weight = FontWeight(PRINT.weight);
                PRINT.size
            }
        };
        self.line(text, size, font)
    }

    pub fn line(&self, text: &str, size: f32, font: gpui::Font) -> Pixels {
        if text.is_empty() {
            return px(0.);
        }
        let text = single_line(text);
        let mut run = self.style.to_run(text.len());
        run.font = font;
        self.system
            .layout_line(
                gpui::SharedString::from(text.into_owned()),
                px(size),
                &[run],
                None,
            )
            .width
            .ceil()
    }
}
