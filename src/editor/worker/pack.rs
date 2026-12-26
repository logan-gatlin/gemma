use super::{Opened, open};
use crate::editor::{
    parcel::{NOTHING, Parcel, amount, shows},
    release, remember,
    sources::Paths,
    workspace::{Revision, Workspace},
};
use crate::export::taken;
use gemma_shared::Real as _;
use std::{error::Error, path::PathBuf};

fn make(mut file: PathBuf, to: PathBuf, replace: bool) -> Result<(), Box<dyn Error>> {
    if !replace && to.exists() {
        return Err(taken(&to).into());
    }
    if file.is_dir() {
        file.push("workspace.json");
    }
    let workspace = Workspace::read(&file)?;
    let file = file.real()?;
    let paths = Paths::of(&file, workspace.project.as_deref());
    let revision = Revision::scene(workspace.text());
    let Opened {
        doc,
        catalog,
        files,
        workspace,
        ..
    } = open(&paths, &revision, None, |_| {})?;
    let (graph, library) = (&doc.graph, &catalog.entries);
    let layout = workspace?;
    if !shows(&layout.panel, graph, library) {
        return Err(NOTHING.into());
    }
    let none = Default::default();
    let title = |node: &gemma::Node| doc.title(graph, &node.id);
    let picks = Workspace::picks(graph, library, &none, title);
    let workspace = Workspace::capture(graph, library, &none, layout);
    let parcel = Parcel::plan(&file, &files, library, workspace, &picks)?;
    for own in &parcel.goods.own {
        println!("{:>10}  {}", amount(own.size), own.name);
    }
    for lacking in &parcel.goods.lacking {
        println!("{} needs {}, which is missing.", lacking.node, lacking.file);
    }
    for later in &parcel.goods.later {
        println!(
            "{} loads {} at the first start.",
            later.name,
            amount(later.size)
        );
    }
    println!("About {}", amount(parcel.size));
    let taken = if replace {
        crate::keeping::Taken::Replace
    } else {
        crate::keeping::Taken::Refuse
    };
    let (size, said) = parcel.write(&to, taken, |_| true)?;
    if let Some(said) = said {
        eprintln!("{said}");
    }
    println!("{} {}", to.display(), amount(size));
    Ok(())
}

pub fn command(words: impl Iterator<Item = String>) -> i32 {
    let (force, words): (Vec<_>, Vec<_>) = words.partition(|word| word == "--force");
    let [file, to] = &*words else {
        eprintln!("Usage: gemma pack PROJECT FILE [--force]");
        return 2;
    };
    remember();
    let made = make(file.into(), to.into(), !force.is_empty());
    release();
    let Err(error) = made else { return 0 };
    eprintln!("gemma pack: {error}");
    1
}
