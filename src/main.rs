mod editor;
mod export;
mod fonts;
mod glsl;
mod icons;
mod keeping;
#[cfg(all(test, target_os = "linux"))]
#[path = "../tests/meter.rs"]
mod meter;
mod naming;
mod page;
#[cfg(test)]
#[path = "../tests/patience.rs"]
mod patience;
mod profile;
mod release;
mod saver;
mod saving;
mod shot;
#[cfg(test)]
#[path = "../tests/shown/mod.rs"]
mod shown;
mod windows;

use editor::{Act, Editor, Ended, Front, Tabs, Told};
use gpui::{AnyView, App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use gpui_component::{
    Root,
    highlighter::{LanguageConfig, LanguageRegistry},
};
use gpui_renderer_wgpu::CosmicTextSystem;
use release::Crash;
use std::{process, sync::Arc, thread};

enum Shown {
    Tabs,
    Scenes(shot::Scenes),
    Act(Act),
    Told([String; 2]),
    Crash(Crash),
    Farewell,
}

impl Shown {
    fn bounds(&self, cx: &App) -> Bounds<gpui::Pixels> {
        let extent = match self {
            Self::Tabs => size(px(1180.), px(760.)),
            Self::Scenes(_) => {
                let (width, height) = shot::VIEW;
                let extent = size(px(width.into()), px(height.into()));
                return Bounds::new(Default::default(), extent);
            }
            Self::Act(act) => {
                let displays = cx.displays().into_iter();
                let rooms = displays.map(|display| display.bounds().size.map(|side| side * 0.9));
                rooms.fold(act.window(), |extent, room| extent.min(&room))
            }
            Self::Told(_) | Self::Crash(_) | Self::Farewell => Told::SIZE,
        };
        Bounds::centered(None, extent, cx)
    }

    fn least(&self) -> gpui::Size<gpui::Pixels> {
        match self {
            Self::Act(_) => size(px(280.), px(200.)),
            Self::Told(_) | Self::Crash(_) | Self::Farewell => Told::SIZE,
            _ => size(px(820.), px(570.)),
        }
    }

    fn view(self, window: &mut gpui::Window, cx: &mut App) -> AnyView {
        window.set_window_title(match &self {
            Self::Act(act) => &act.name,
            Self::Told([name, _]) => name,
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
            Self::Act(act) => cx.new(|cx| Front::new(act, window, cx)).into(),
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

fn main() {
    let mut words = std::env::args().skip(1);
    let first = words.next();
    if first.as_deref() == Some("inspect-folder") {
        exit(i32::from(editor::inspect().is_err()));
    }
    let mut code = 0;
    let leaves = first.as_deref() == Some("remove");
    if !leaves {
        release::hold();
    }
    if let Some("pack" | "page" | "demos" | "shot") = first.as_deref() {
        gemma::rehearse();
    }
    let shown = match first.as_deref() {
        None => {
            release::settle_in();
            editor::share();
            Crash::last().map_or(Shown::Tabs, Shown::Crash)
        }
        Some("remove") if gemma_start::shows() => Shown::Farewell,
        Some("remove") => exit(release::part()),
        Some("install") => exit(release::install()),
        Some("follow") => exit(release::followed(words)),
        Some("version") => {
            println!("{}", release::full());
            return;
        }
        Some("profile") => exit(profile::command(words)),
        Some("export") => exit(export::command(words)),
        Some("play") => match editor::play(words) {
            Ok(act) => {
                thread::spawn(|| {
                    for note in saver::recover() {
                        eprintln!("{note}");
                    }
                });
                Shown::Act(act)
            }
            Err(Ended { code: ended, said }) => {
                code = ended;
                Shown::Told(said.unwrap_or_else(|| exit(code)))
            }
        },
        Some("pack") => exit(editor::pack(words)),
        Some("page") => exit(page::command(words)),
        Some("save") => exit(saver::command()),
        Some("demos") => exit(shot::demos::command(words)),
        Some("windows") => exit(windows::command()),
        Some("kinds") => {
            editor::remember();
            exit(editor::describe_kinds(words.any(|word| word == "--told")))
        }
        Some("shot") => Shown::Scenes(shot::command(words).unwrap_or_else(|code| exit(code))),
        Some(_) => {
            eprintln!(
                "Usage: gemma [play | pack | page | profile | export | shot | demos | windows | kinds | version | install | remove]"
            );
            exit(2)
        }
    };
    #[cfg(target_os = "linux")]
    if !matches!(shown, Shown::Scenes(_)) && gpui::guess_compositor() == "headless" {
        release::explain(&"There is no desktop here.");
        exit(1);
    }
    if matches!(shown, Shown::Tabs) {
        release::begin();
        let _ = release::hang();
    }
    editor::remember();
    let mut app = gpui_platform::application().with_assets(icons::Icons);
    if !cfg!(target_os = "linux") {
        app = app.with_text_system(Arc::new(CosmicTextSystem::new(fonts::TEXT)));
    }
    app.run(move |cx: &mut App| {
        if let Err(error) = cx.text_system().add_fonts(fonts::all()) {
            eprintln!("Gemma could not load its fonts: {error}");
        }
        let text = cx.text_system().clone();
        cx.background_spawn(async move { fonts::warm(&text) })
            .detach();
        gpui_component::init(cx);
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
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(shown.bounds(cx))),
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
            Err(_) if leaves => exit(depart()),
            Err(error) => {
                release::explain(&error);
                exit(1);
            }
        })
        .detach();
        cx.activate(true);
    });
    editor::release();
    release::end();
    release::restart();
    exit(code)
}

fn depart() -> i32 {
    let asked = "Remove Gemma? Your projects stay in the Documents folder.";
    if gemma_start::agreed("Gemma", asked) {
        release::part()
    } else {
        1
    }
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
