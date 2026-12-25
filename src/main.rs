mod editor;
mod export;
mod fonts;
mod icons;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/meter.rs"]
mod meter;
#[cfg(test)]
#[path = "../tests/patience.rs"]
mod patience;
mod profile;
#[cfg(unix)]
mod saver;
mod saving;
mod shot;
#[cfg(test)]
#[path = "../tests/shown/mod.rs"]
mod shown;
mod windows;

use editor::{Editor, Tabs};
use gpui::{AnyView, App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use gpui_component::{
    Root, Theme, ThemeMode,
    highlighter::{LanguageConfig, LanguageRegistry},
};
use std::process::exit;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(not(test))]
    gemma::carry_bun(include_bytes!(concat!(env!("OUT_DIR"), "/bun.zip")));
    let mut words = std::env::args().skip(1);
    let scenes = match words.next().as_deref() {
        None => None,
        Some("profile") => exit(profile::command(words)),
        Some("export") => exit(export::command(words)),
        Some("play") => exit(editor::play(words)),
        #[cfg(unix)]
        Some("save") => exit(saver::command()),
        Some("demos") => exit(shot::demos::command(words)),
        Some("windows") => exit(windows::command()),
        Some("kinds") => {
            editor::remember();
            exit(editor::describe_kinds())
        }
        Some("shot") => Some(shot::command(words).unwrap_or_else(|code| exit(code))),
        Some(_) => {
            eprintln!("Usage: gemma [play | profile | export | shot | demos | windows | kinds]");
            exit(2)
        }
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
            theme.selection = gpui::rgba(0x75baff66).into();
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
                let view: AnyView = match scenes {
                    Some(scenes) => cx.new(|cx| Editor::filming(scenes, window, cx)).into(),
                    None => cx.new(|cx| Tabs::new(window, cx)).into(),
                };
                cx.new(|cx| Root::new(view, window, cx))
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
