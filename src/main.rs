mod editor;
mod export;
mod file_kinds;
#[cfg(test)]
#[path = "../tests/fixture.rs"]
mod fixture;
mod fonts;
mod glsl;
mod habits;
mod icons;
mod keeping;
mod mcp;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/meter.rs"]
mod meter;
mod naming;
mod page;
#[cfg(test)]
#[path = "../tests/patience.rs"]
mod patience;
mod peers;
mod profile;
mod release;
mod saver;
mod saving;
mod scans;
mod settings;
mod shot;
#[cfg(test)]
#[path = "../tests/shown/mod.rs"]
mod shown;
mod sound_file;
mod touch;
mod vector;
mod windows;

use editor::{Editor, Ended, Tabs, Told};
use gpui::{AnyView, App, AppContext, Bounds, DisplayId, WindowBounds, WindowOptions, px, size};
use gpui_component::{
    Root,
    highlighter::{LanguageConfig, LanguageRegistry},
};
use gpui_renderer_wgpu::CosmicTextSystem;
use release::{Crash, Way};
use std::{process, sync::Arc};

enum Shown {
    Tabs,
    Scenes(shot::Scenes),
    Told([String; 2]),
    Retry([String; 2]),
    Crash(Crash),
    Farewell,
}

impl Shown {
    fn bounds(&self, cx: &App) -> (WindowBounds, Option<DisplayId>) {
        let extent = match self {
            Self::Tabs => return habits::frame(cx),
            Self::Scenes(_) => {
                let (width, height) = shot::VIEW;
                let extent = size(px(width.into()), px(height.into()));
                let bounds = Bounds::new(Default::default(), extent);
                return (WindowBounds::Windowed(bounds), None);
            }
            Self::Told([_, note]) | Self::Retry([_, note]) => {
                let more = note.matches("\n\n").take(3).count() as f32;
                Told::SIZE + size(px(0.), px(72. * more))
            }
            Self::Crash(_) | Self::Farewell => Told::SIZE,
        };
        let bounds = Bounds::centered(None, extent, cx);
        (WindowBounds::Windowed(bounds), None)
    }

    fn least(&self) -> gpui::Size<gpui::Pixels> {
        match self {
            Self::Told(_) | Self::Retry(_) | Self::Crash(_) | Self::Farewell => Told::SIZE,
            _ => size(px(820.), px(570.)),
        }
    }

    fn view(self, window: &mut gpui::Window, cx: &mut App) -> AnyView {
        window.set_window_title(match &self {
            Self::Told([name, _]) | Self::Retry([name, _]) => name,
            _ => "Gemma",
        });
        match self {
            Self::Tabs => {
                let tabs = cx.new(|cx| Tabs::new(window, cx));
                let left = cx.background_spawn(async { saver::recover() });
                tabs.update(cx, |tabs, cx| tabs.note(left, cx));
                tabs.into()
            }
            Self::Scenes(scenes) => cx.new(|cx| Editor::filming(scenes, window, cx)).into(),
            Self::Retry(said) => cx.new(|cx| Told::retry(said, window, cx)).into(),
            Self::Told(said) => cx.new(|cx| Told::new(said, window, cx)).into(),
            Self::Crash(crash) => cx.new(|cx| Told::crash(crash, window, cx)).into(),
            Self::Farewell => cx.new(|cx| Told::farewell(window, cx)).into(),
        }
    }
}

fn exit(code: i32) -> ! {
    gemma::left();
    process::exit(code)
}

fn bare() -> bool {
    #[cfg(target_os = "linux")]
    return gpui::guess_compositor() == "headless";
    #[cfg(not(target_os = "linux"))]
    false
}

fn begin() -> Shown {
    let way = if bare() { Way::Own } else { release::way() };
    match way {
        Way::Own => Shown::Tabs,
        Way::Gone => exit(0),
        Way::Crashed(crash) => Shown::Crash(crash),
    }
}

fn main() {
    let mut words = std::env::args();
    let called = words.next().unwrap_or_default();
    let first = words.next();
    if first.as_deref() == Some("midi-clock") {
        process::exit(
            words
                .next()
                .map_or(1, |name| gemma::devices::midi_clock(&name)),
        );
    }
    if first.as_deref() == Some("inspect-folder") {
        exit(i32::from(editor::inspect().is_err()));
    }
    if first.as_deref() == Some("scan-file") {
        exit(scans::command(words));
    }
    if first.as_deref() == Some("vector-file") {
        exit(vector::command());
    }
    let mut code = 0;
    if first.as_deref() == Some("mcp") {
        exit(mcp::command(words));
    }
    let mut args: Vec<_> = words.collect();
    let mut setup = None;
    if let Some("pack" | "page" | "export" | "play" | "lend") = first.as_deref()
        && let Some(at) = args.iter().position(|word| word == "--setup")
    {
        if at + 1 == args.len() || args[at + 1].trim().is_empty() {
            eprintln!("Give the name of a setup after --setup.");
            exit(2);
        }
        args.remove(at);
        setup = Some(args.remove(at));
    }
    let setup = setup.as_deref();
    let mut words = args.into_iter();
    let leaves = first.as_deref() == Some("remove");
    if !leaves {
        release::hold();
    }
    if let Some("pack" | "page" | "demos" | "shot") = first.as_deref() {
        gemma::rehearse();
    }
    if let Some("demos" | "shot") = first.as_deref() {
        settings::stay_usual();
    }
    settings::prepare();
    let shown = match first.as_deref() {
        None if called.ends_with("Install Gemma") => Shown::Told(release::install().1),
        None => begin(),
        Some("remove") => Shown::Farewell,
        Some("install") => {
            let (done, said) = release::install();
            println!("{}", said.join("\n\n"));
            exit(i32::from(!done))
        }
        Some("version") => {
            println!("{}", release::full());
            return;
        }
        Some("profile") => exit(profile::command(words)),
        Some("slow") => exit(touch::command(words)),
        Some("export") => exit(export::command(words, setup)),
        Some("retry") => {
            let (Some(name), Some(reason)) = (words.next(), words.next()) else {
                exit(2)
            };
            Shown::Retry([name, format!("{reason} Gemma will keep trying.")])
        }
        Some("play") => {
            let Ended { code: ended, said } = editor::play(words, setup);
            code = ended;
            Shown::Told(said.unwrap_or_else(|| exit(code)))
        }
        Some("lend") => exit(editor::lend(words, setup)),
        Some("pack") => exit(editor::pack(words, setup)),
        Some("page") => exit(page::command(words, setup)),
        Some("save") => exit(saver::command()),
        Some("sound-file") => exit(sound_file::command(words)),
        Some("demos") => exit(shot::demos::command(words)),
        Some("windows") => exit(windows::command()),
        Some("kinds") => {
            editor::remember();
            exit(editor::describe_kinds(words.any(|word| word == "--told")))
        }
        Some("shot") => Shown::Scenes(shot::command(words).unwrap_or_else(|code| exit(code))),
        Some(path) if editor::ask_for(path) => begin(),
        Some(_) => {
            eprintln!(
                "Usage: gemma [PROJECT | play | lend | pack | page | profile | slow | export | shot | demos | windows | kinds | mcp | version | install | remove]"
            );
            exit(2)
        }
    };
    if !matches!(shown, Shown::Scenes(_)) && bare() {
        release::explain(&"There is no desktop here.");
        exit(1);
    }
    if matches!(shown, Shown::Tabs) {
        release::begin();
        let _ = release::hang();
    }
    let retry = matches!(shown, Shown::Retry(_));
    editor::remember();
    let mut app = gpui_platform::application().with_assets(icons::Icons);
    if !cfg!(target_os = "linux") {
        app = app.with_text_system(Arc::new(CosmicTextSystem::new(fonts::TEXT)));
    }
    app.run(move |cx: &mut App| {
        if let Err(error) = cx.text_system().add_fonts(fonts::all()) {
            eprintln!("Gemma could not load its fonts: {error}");
        }
        fonts::warm(cx);
        gpui_component::init(cx);
        settings::follow(cx);
        Editor::bind_keys(cx);
        Editor::dress(cx);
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
        let (bounds, display_id) = shown.bounds(cx);
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                display_id,
                window_min_size: Some(shown.least()),
                app_id: Some("gemma".into()),
                icon: Some(icons::program().into()),
                ..Default::default()
            },
            move |window, cx| {
                let view = shown.view(window, cx);
                cx.new(|cx| Root::new(view, window, cx))
            },
        );
        cx.spawn(async move |_| match window.await {
            Ok(_) => release::opened(),
            Err(error) => {
                release::explain(&error);
                exit(1);
            }
        })
        .detach();
        cx.activate(true);
    });
    if retry {
        gemma_start::watch::closed();
    }
    editor::release();
    settings::finish();
    habits::finish();
    peers::part();
    release::end();
    gemma::left();
    release::restart();
    process::exit(code)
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
