use super::{Catalog, Document, Job, Opened, Painter, heed, line, listen, open, serve};
use crate::editor::{
    playback::Playback, projects::title, release, remember, sources::Paths, windows::Windows,
    workspace::Workspace,
};
use futures::{StreamExt as _, channel::mpsc as asynchronous, executor::block_on, future::ready};
use gemma::{LiveGraph, devices::Devices};
use gemma_start::watch;
use std::{
    error::Error,
    path::{Path, PathBuf},
    process,
    sync::{Arc, OnceLock, mpsc},
    thread,
    time::Instant,
};

pub(super) struct Show {
    pub doc: Document,
    pub catalog: Catalog,
    pub paths: Paths,
}

pub fn say_webcams(live: &mut LiveGraph, command: &str) {
    let webcams = live.webcams().unwrap_or_default();
    for line in webcams.iter().flatten() {
        eprintln!("gemma {command}: {line}");
    }
}

static SHOW: OnceLock<(Devices, gemma::Interrupt)> = OnceLock::new();

fn stop() {
    if let Some((devices, _)) = SHOW.get() {
        devices.close();
    }
    gemma::left();
}

impl Show {
    pub fn lent(file: &Path, text: &str) -> Result<Self, Box<dyn Error>> {
        let workspace = Workspace::parse(text.as_bytes())?;
        let paths = Paths::of(file, workspace.project.as_deref());
        Self::open(paths, workspace, "lend")
    }

    fn open(paths: Paths, workspace: Workspace, command: &str) -> Result<Self, Box<dyn Error>> {
        let packages = gemma::Project::restore(&paths.root).err();
        let Opened {
            mut doc,
            catalog,
            workspace,
            warning,
            ..
        } = open(&paths, Ok(Some(workspace)), None, |_| {})?;
        workspace?;
        for trouble in [warning, packages].into_iter().flatten() {
            eprintln!("gemma {command}: {trouble}");
        }
        say_webcams(&mut doc.live, command);
        Ok(Self {
            doc,
            catalog,
            paths,
        })
    }

    fn run(file: PathBuf, setup: Option<&str>) -> Result<(), (i32, String)> {
        let (jobs, requests) = line();
        let watched = watch::watching();
        let windows = Windows::new(true);
        if watched {
            let jobs = Arc::downgrade(&jobs);
            let windows = windows.clone();
            let waiting = windows.clone();
            watch::listen(
                move |answer| {
                    if let Some(jobs) = jobs.upgrade() {
                        let windows = windows.clone();
                        let _ = jobs.send(Job::Ask(Box::new(move |_| windows.check(answer))));
                    }
                },
                move || {
                    !waiting.checking()
                        && SHOW.get().is_some_and(|(_, engine)| engine.allowed_time())
                },
                stop,
            )
            .map_err(|error| (1, error.to_string()))?;
        }
        let (_, paths, workspace) = Workspace::project(file, setup).map_err(|e| (2, e))?;
        let Self {
            mut doc,
            catalog,
            paths,
        } = Self::open(paths, workspace, "play").map_err(|error| (2, error.to_string()))?;
        let devices = Devices::new(true);
        if watched {
            let _ = SHOW.set((devices.clone(), doc.live.interrupt_handle()));
        }
        heed(&devices, &windows, &jobs);
        listen(&doc.live.interrupt_handle(), &jobs);
        let nodes = doc.monitors().into_iter();
        let nodes = nodes.map(|(node, monitor)| (node.to_owned(), monitor.to_owned()));
        let (ended, end) = mpsc::channel();
        windows.show(nodes.collect(), move |result| {
            if watched && result.is_ok() {
                watch::closed();
            }
            let _ = ended.send(result);
            drop(jobs);
        });
        doc.windows = windows;
        let mut clock = Playback::new(Instant::now());
        clock.alone = Some("play");
        clock.devices = Some(devices);
        let (replies, news) = asynchronous::unbounded();
        thread::spawn(move || block_on(news.for_each(|_| ready(()))));
        serve(
            doc,
            catalog,
            paths,
            &requests,
            &replies,
            clock,
            Painter::default(),
        );
        end.recv()
            .map_err(|e| (1, e.to_string()))?
            .map_err(|e| (1, e))
    }
}

pub struct Ended {
    pub code: i32,
    pub said: Option<[String; 2]>,
}

fn told(name: &str, error: &str) -> Option<[String; 2]> {
    use std::io::IsTerminal as _;
    if watch::watching() {
        watch::failed(error);
        return None;
    }
    gemma_start::fault(error);
    (!std::io::stderr().is_terminal() && !std::io::stdout().is_terminal())
        .then(|| [name, error].map(str::to_owned))
}

pub fn heed_signs() {
    let _ = crate::release::hang();
    if let Some(rung) = crate::release::rung() {
        thread::spawn(move || {
            if block_on(rung).is_ok() {
                if watch::watching() {
                    watch::closed();
                }
                stop();
                release();
                process::exit(1);
            }
        });
    }
}

pub fn command(mut words: impl Iterator<Item = String>, setup: Option<&str>) -> Ended {
    let (Some(file), None) = (words.next(), words.next()) else {
        eprintln!("Usage: gemma play PROJECT [--setup NAME]");
        return Ended {
            code: 2,
            said: None,
        };
    };
    remember();
    heed_signs();
    let file = PathBuf::from(file);
    let name = title(&file);
    let _stage = gemma_shared::perform();
    let ended = Show::run(file, setup);
    if let Some((devices, _)) = SHOW.get() {
        devices.close();
    }
    release();
    match ended {
        Ok(()) => Ended {
            code: 0,
            said: None,
        },
        Err((code, error)) => Ended {
            code,
            said: told(&name, &error),
        },
    }
}
