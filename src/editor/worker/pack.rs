use super::{Opened, open};
use crate::editor::{
    parcel::{NOTHING, Parcel, amount, shows, stored},
    release, remember,
    sources::Paths,
    workspace::{Revision, Workspace},
};
use crate::{export, keeping::Taken};
use gemma_shared::Real as _;
use std::{error::Error, path::PathBuf, time::Duration};

const LOADING: Duration = Duration::from_secs(60);

fn make(mut file: PathBuf, to: PathBuf, taken: Taken) -> Result<(), Box<dyn Error>> {
    if taken == Taken::Refuse && to.exists() {
        return Err(export::taken(&to).into());
    }
    if file.is_dir() {
        file.push("workspace.json");
    }
    let workspace = Workspace::read(&file)?;
    let file = file.real()?;
    let paths = Paths::of(&file, workspace.project.as_deref());
    let revision = Revision::scene(workspace.text());
    let Opened {
        mut doc,
        catalog,
        files,
        workspace,
        ..
    } = open(&paths, &revision, None, |_| {})?;
    let layout = workspace?;
    if !shows(&layout.panel, &doc.graph, &catalog.entries) {
        return Err(NOTHING.into());
    }
    if !doc.live.scout(LOADING)? {
        let seconds = LOADING.as_secs();
        eprintln!("Still at work after {seconds} s. What is kept later is not in the program.");
    }
    let stored = stored(&mut doc.live)?;
    let (graph, library) = (&doc.graph, &catalog.entries);
    let none = Default::default();
    let title = |node: &gemma::Node| doc.title(graph, &node.id);
    let picks = Workspace::picks(graph, library, &none, title);
    let workspace = Workspace::capture(graph, library, &none, layout);
    let parcel = Parcel::plan(&file, &files, library, workspace, &picks, stored)?;
    for own in &parcel.goods.own {
        println!("{:>10}  {}", amount(own.size), own.name);
    }
    for lacking in &parcel.goods.lacking {
        println!("{} needs {}, which is missing.", lacking.node, lacking.file);
    }
    for kept in &parcel.goods.kept {
        println!("{:>10}  {}", amount(kept.size), kept.name);
    }
    for (name, size) in &parcel.goods.later {
        let size = size.map_or("size unknown".into(), amount);
        println!("{size:>10}  {name}, loaded at the first start");
    }
    let whole = Default::default();
    println!("About {}", amount(parcel.weight(&whole)));
    let made = parcel.write(&to, &taken, &whole, |_| true);
    let (size, said) = made.map_err(|error| export::refused(&to, error.into()))?;
    println!("{} {}", to.display(), amount(size));
    if let Some(said) = said {
        eprintln!("{said}");
    }
    Ok(())
}

pub fn command(words: impl Iterator<Item = String>) -> i32 {
    let (force, words): (Vec<_>, Vec<_>) = words.partition(|word| word == "--force");
    let [file, to] = &*words else {
        eprintln!("Usage: gemma pack PROJECT FILE [--force]");
        return 2;
    };
    remember();
    let taken = if force.is_empty() {
        Taken::Refuse
    } else {
        Taken::Replace
    };
    let made = make(file.into(), to.into(), taken);
    release();
    let Err(error) = made else { return 0 };
    eprintln!("gemma pack: {error}");
    1
}
