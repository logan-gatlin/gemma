use super::{Catalog, Document, Opened, Painter, heed, line, open, serve};
use crate::editor::{
    playback::Playback,
    release, remember,
    sources::Paths,
    windows::Windows,
    workspace::{Revision, Workspace},
};
use futures::{StreamExt as _, channel::mpsc as asynchronous, executor::block_on, future::ready};
use gemma::{LiveGraph, devices::Devices};
use std::{error::Error, path::PathBuf, sync::mpsc, thread, time::Instant};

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

impl Show {
    fn open(mut file: PathBuf) -> Result<Self, Box<dyn Error>> {
        if file.is_dir() {
            file.push("workspace.json");
        }
        let workspace = Workspace::read(&file)?;
        let paths = Paths::of(&file.canonicalize()?, workspace.project.as_deref());
        let Opened {
            mut doc,
            catalog,
            workspace,
            warning,
            packages,
            ..
        } = open(&paths, &Revision::scene(workspace.text()?), None, |_| {})?;
        workspace?;
        for trouble in [warning, packages].into_iter().flatten() {
            eprintln!("gemma play: {trouble}");
        }
        if !say_webcams(&mut doc.live) && doc.monitors().is_empty() {
            return Err("There is no Screen and no Virtual Webcam in this project.".into());
        }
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

pub fn command(mut words: impl Iterator<Item = String>) -> i32 {
    let (Some(file), None) = (words.next(), words.next()) else {
        eprintln!("Usage: gemma play PROJECT");
        return 2;
    };
    remember();
    let _stage = gemma_shared::perform();
    let show = Show::open(file.into()).map_err(|error| (2, error.to_string()));
    let ended = show.and_then(|show| show.run().map_err(|error| (1, error)));
    release();
    let Err((code, error)) = ended else { return 0 };
    eprintln!("gemma play: {error}");
    code
}
