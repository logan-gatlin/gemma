use super::{Opened, open};
use crate::editor::{
    parcel::Parcel,
    release, remember,
    sources::Paths,
    workspace::{Revision, Workspace},
};
use std::{error::Error, path::PathBuf};

fn megabytes(size: u64) -> String {
    format!("{:.1} MB", size as f64 / 1e6)
}

fn make(mut file: PathBuf, to: PathBuf) -> Result<(), Box<dyn Error>> {
    if file.is_dir() {
        file.push("workspace.json");
    }
    let workspace = Workspace::read(&file)?;
    let file = file.canonicalize()?;
    let paths = Paths::of(&file, workspace.project.as_deref());
    let revision = Revision::scene(workspace.text()?);
    let Opened {
        doc,
        catalog,
        files,
        workspace,
        ..
    } = open(&paths, &revision, None, |_| {})?;
    let (graph, library) = (&doc.graph, &catalog.entries);
    let none = Default::default();
    let title = |node: &gemma::Node| library[&node.kind].metadata.name.clone();
    let picks = Workspace::picks(graph, library, &none, title);
    let workspace = Workspace::capture(graph, library, &none, workspace?);
    let parcel = Parcel::plan(&file, &files, workspace, &picks)?;
    for own in &parcel.goods.own {
        println!("{:>10}  {}", megabytes(own.size), own.name);
    }
    for lacking in &parcel.goods.lacking {
        println!("{} needs {}, which is missing.", lacking.node, lacking.file);
    }
    println!("About {}", megabytes(parcel.size));
    let size = parcel.write(&to, |_| true)?;
    println!("{} {}", to.display(), megabytes(size));
    Ok(())
}

pub fn command(mut words: impl Iterator<Item = String>) -> i32 {
    let (Some(file), Some(to), None) = (words.next(), words.next(), words.next()) else {
        eprintln!("Usage: gemma pack PROJECT FILE");
        return 2;
    };
    remember();
    let made = make(file.into(), to.into());
    release();
    let Err(error) = made else { return 0 };
    eprintln!("gemma pack: {error}");
    1
}
