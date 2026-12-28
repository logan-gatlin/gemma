use super::{Catalog, Document, Opened, Painter, heed, line, listen, open, serve};
use crate::editor::{
    playback::Playback,
    projects::title,
    release, remember,
    sources::Paths,
    windows::Windows,
    workspace::{Revision, Workspace},
};
use futures::{StreamExt as _, channel::mpsc as asynchronous, executor::block_on, future::ready};
use gemma::{LiveGraph, devices::Devices};
use std::{error::Error, path::PathBuf, process, sync::mpsc, thread, time::Instant};

struct Show {
    doc: Document,
    catalog: Catalog,
    paths: Paths,
}

pub fn say_webcams(live: &mut LiveGraph) {
    let webcams = live.webcams().unwrap_or_default();
    for line in webcams.iter().flatten() {
        eprintln!("gemma play: {line}");
    }
}

impl Show {
    fn open(file: PathBuf) -> Result<Self, Box<dyn Error>> {
        let (_, paths, workspace) = Workspace::project(file)?;
        let packages = gemma::Project::restore(&paths.root).err();
        let Opened {
            mut doc,
            catalog,
            workspace,
            warning,
            ..
        } = open(
            &paths,
            Revision::scene(workspace.text()).parse().clone(),
            None,
            |_| {},
        )?;
        workspace?;
        for trouble in [warning, packages].into_iter().flatten() {
            eprintln!("gemma play: {trouble}");
        }
        say_webcams(&mut doc.live);
        Ok(Self {
            doc,
            catalog,
            paths,
        })
    }

    fn run(self) -> Result<(), String> {
        let Self {
            mut doc,
            catalog,
            paths,
        } = self;
        let (jobs, requests) = line();
        let (devices, windows) = (Devices::new(true), Windows::new(true));
        heed(&devices, &windows, &jobs);
        listen(&doc.live.interrupt_handle(), &jobs);
        let nodes = doc.monitors().into_iter();
        let nodes = nodes.map(|(node, monitor)| (node.to_owned(), monitor.to_owned()));
        let (ended, end) = mpsc::channel();
        windows.show(nodes.collect(), move |result| {
            let _ = ended.send(result);
            drop(jobs);
        });
        doc.windows = windows;
        let mut clock = Playback::new(Instant::now());
        clock.alone = true;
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
        end.recv().map_err(|e| e.to_string())?
    }
}

pub struct Ended {
    pub code: i32,
    pub said: Option<[String; 2]>,
}

fn told(name: &str, error: &str) -> Option<[String; 2]> {
    use std::io::IsTerminal as _;
    gemma_start::fault(error);
    (!std::io::stderr().is_terminal() && !std::io::stdout().is_terminal())
        .then(|| [name, error].map(str::to_owned))
}

fn heed_signs() {
    let _ = crate::release::hang();
    if let Some(rung) = crate::release::rung() {
        thread::spawn(move || {
            if block_on(rung).is_ok() {
                release();
                gemma::left();
                process::exit(1);
            }
        });
    }
}

pub fn command(mut words: impl Iterator<Item = String>) -> Ended {
    let (Some(file), None) = (words.next(), words.next()) else {
        eprintln!("Usage: gemma play PROJECT");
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
    let show = Show::open(file).map_err(|error| (2, error.to_string()));
    let ended = show.and_then(|show| show.run().map_err(|error| (1, error)));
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
