use super::{Catalog, Document, Opened, Painter, heed, line, open, serve};
use crate::editor::{
    panel::Panel,
    playback::Playback,
    projects::title,
    release, remember,
    sources::Paths,
    windows::Windows,
    workspace::{Revision, Workspace},
};
use futures::{StreamExt as _, channel::mpsc as asynchronous, executor::block_on, future::ready};
use gemma::{LiveGraph, devices::Devices};
use std::{error::Error, fs::File, path::PathBuf, sync::mpsc, thread, time::Instant};

pub struct Act {
    pub name: String,
    pub(in crate::editor) paths: Paths,
    pub(in crate::editor) text: String,
    pub(in crate::editor) panel: Panel,
    pub(in crate::editor) stage: Option<File>,
}

struct Show {
    doc: Document,
    catalog: Catalog,
    paths: Paths,
}

pub fn say_webcams(live: &mut LiveGraph) -> bool {
    let webcams = live.webcams().unwrap_or_default();
    for line in webcams.iter().flatten() {
        eprintln!("gemma play: {line}");
    }
    !webcams.is_empty()
}

impl Act {
    fn read(file: PathBuf) -> Result<Self, Box<dyn Error>> {
        let workspace = Workspace::read(&file)?;
        let file = file.canonicalize()?;
        Ok(Self {
            name: title(&file),
            paths: Paths::of(&file, workspace.project.as_deref()),
            text: workspace.text()?,
            panel: workspace.layout.panel,
            stage: gemma_shared::perform(),
        })
    }
}

impl Show {
    fn open(act: Act) -> Result<Self, Box<dyn Error>> {
        let packages = gemma::Project::restore(&act.paths.root).err();
        let Opened {
            mut doc,
            catalog,
            workspace,
            warning,
            ..
        } = open(&act.paths, &Revision::scene(act.text), None, |_| {})?;
        workspace?;
        for trouble in [warning, packages].into_iter().flatten() {
            eprintln!("gemma play: {trouble}");
        }
        if !say_webcams(&mut doc.live) && doc.monitors().is_empty() {
            let lacks = "There is no panel, no Screen and no Virtual Webcam in this project.";
            return Err(lacks.into());
        }
        Ok(Self {
            doc,
            catalog,
            paths: act.paths,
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
        let nodes = doc.monitors().into_iter();
        let nodes = nodes.map(|(node, monitor)| (node.to_owned(), monitor.to_owned()));
        let (ended, end) = mpsc::channel();
        windows.show(nodes.collect(), None, move |result| {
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

pub fn told(name: &str, error: &str) -> Option<[String; 2]> {
    println!("{error}");
    gemma_start::shows().then(|| [name, error].map(str::to_owned))
}

pub fn command(mut words: impl Iterator<Item = String>) -> Result<Act, Ended> {
    let (Some(file), None) = (words.next(), words.next()) else {
        eprintln!("Usage: gemma play PROJECT");
        return Err(Ended {
            code: 2,
            said: None,
        });
    };
    remember();
    let mut file = PathBuf::from(file);
    if file.is_dir() {
        file.push("workspace.json");
    }
    let name = title(&file);
    let act = Act::read(file).map_err(|error| (2, error.to_string()));
    let ended = match act {
        Ok(act) if act.panel.controls().next().is_some() => return Ok(act),
        Ok(mut act) => {
            let _stage = act.stage.take();
            let show = Show::open(act).map_err(|error| (2, error.to_string()));
            show.and_then(|show| show.run().map_err(|error| (1, error)))
        }
        Err(error) => Err(error),
    };
    release();
    Err(match ended {
        Ok(()) => Ended {
            code: 0,
            said: None,
        },
        Err((code, error)) => Ended {
            code,
            said: told(&name, &error),
        },
    })
}
