mod editor;
mod export;
mod fonts;
mod icons;
#[cfg(test)]
#[path = "../tests/patience.rs"]
mod patience;
mod profile;
mod shot;
#[cfg(test)]
#[path = "../tests/shown/mod.rs"]
mod shown;

use editor::Editor;
use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use gpui_component::{
    Root, Theme, ThemeMode,
    highlighter::{LanguageConfig, LanguageRegistry},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(not(test))]
    gemma::carry_bun(include_bytes!(concat!(env!("OUT_DIR"), "/bun.zip")));
    if let Some(code) = profile::command().or_else(export::command) {
        std::process::exit(code);
    }
    let scenes = match shot::role() {
        shot::Role::Editor => None,
        shot::Role::Film(scenes) => Some(scenes),
        shot::Role::Exit(code) => std::process::exit(code),
    };
    editor::remember();
    let app = gpui_platform::application().with_assets(icons::Icons);
    app.run(move |cx: &mut App| {
        if let Err(error) = cx.text_system().add_fonts(fonts::all()) {
            eprintln!("Gemma could not load its fonts: {error}");
        }
        gpui_component::init(cx);
        Editor::bind_keys(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        Theme::update(cx, |theme| {
            theme.font_family = fonts::TEXT.into();
            theme.mono_font_family = fonts::CODE.into();
        });
        LanguageRegistry::singleton().register(
            "javascript",
            &LanguageConfig::new(
                "javascript",
                tree_sitter_javascript::LANGUAGE.into(),
                vec![],
                tree_sitter_javascript::HIGHLIGHT_QUERY,
                "",
                tree_sitter_javascript::LOCALS_QUERY,
            ),
        );
        LanguageRegistry::singleton().register(
            "typescript",
            &LanguageConfig::new(
                "typescript",
                tree_sitter_typescript::LANGUAGE_TSX.into(),
                vec![],
                &typescript_queries(),
                "",
                tree_sitter_typescript::LOCALS_QUERY,
            ),
        );
        LanguageRegistry::singleton().register(
            "wgsl",
            &LanguageConfig::new(
                "wgsl",
                tree_sitter_wgsl_bevy::LANGUAGE.into(),
                vec![],
                include_str!("wgsl.scm"),
                "",
                "",
            ),
        );
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = if scenes.is_some() {
            let (width, height) = shot::VIEW;
            Bounds::new(
                Default::default(),
                size(px(width.into()), px(height.into())),
            )
        } else {
            Bounds::centered(None, size(px(1180.), px(760.)), cx)
        };
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(820.), px(570.))),
                app_id: Some("gemma".into()),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("Gemma");
                let editor = cx.new(|cx| match scenes {
                    Some(scenes) => Editor::filming(scenes, window, cx),
                    None => Editor::new(window, cx),
                });
                cx.new(|cx| Root::new(editor, window, cx))
            },
        );
        cx.spawn(async move |_| {
            window.await.expect("a window");
        })
        .detach();
        cx.activate(true);
    });
    editor::release();
    Ok(())
}

fn typescript_queries() -> String {
    format!(
        "{}\n{}",
        tree_sitter_javascript::HIGHLIGHT_QUERY,
        tree_sitter_typescript::HIGHLIGHTS_QUERY
    )
}

#[test]
fn typescript_highlighting_parses_node_modules_and_annotations() {
    let language = tree_sitter_typescript::LANGUAGE_TSX.into();
    tree_sitter::Query::new(&language, &typescript_queries()).unwrap();
}

#[test]
fn wgsl_highlighting_query_matches_the_grammar() {
    let language = tree_sitter_wgsl_bevy::LANGUAGE.into();
    tree_sitter::Query::new(&language, include_str!("wgsl.scm")).unwrap();
}
