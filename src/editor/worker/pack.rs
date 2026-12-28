use super::{Opened, open};
use crate::editor::{
    parcel::{Packing, Parcel, amount, presentation, stored},
    release, remember,
    workspace::Workspace,
};
use crate::{export, keeping::Taken};
use std::{error::Error, path::PathBuf, time::Duration};

const LOADING: Duration = Duration::from_secs(60);

fn make(
    file: PathBuf,
    to: PathBuf,
    taken: Taken,
    watch: bool,
    setup: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    if taken == Taken::Refuse && to.exists() {
        return Err(export::taken(&to).into());
    }
    let (file, paths, saved) = Workspace::project(file, setup)?;
    let Opened {
        mut doc,
        catalog,
        files,
        workspace,
        ..
    } = open(&paths, Ok(Some(saved)), None, |_| {})?;
    let layout = workspace?;
    if !doc.live.scout(LOADING)? {
        let seconds = LOADING.as_secs();
        eprintln!("Still at work after {seconds} s. What is kept later is not in the program.");
    }
    let stored = stored(&mut doc.live)?;
    presentation(&files.project, &doc.graph, stored.0.presents).check("pack")?;
    let (graph, library) = (&doc.graph, &catalog.entries);
    let workspace = Workspace::capture(
        graph,
        library,
        doc.live.interfaces(),
        &Default::default(),
        layout,
    );
    let parcel = Parcel::plan(&file, &files, library, workspace, stored)?;
    if let Some(warning) = parcel.warning {
        eprintln!("gemma pack: {warning}");
    }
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
    let whole = Packing {
        watch,
        ..Packing::default()
    };
    println!("About {}", amount(parcel.weight(&whole.left)));
    let made = parcel.write(&to, &taken, &whole, |_| true);
    let (size, said) = made.map_err(|error| export::refused(&to, error.into()))?;
    println!("{} {}", to.display(), amount(size));
    if let Some(said) = said {
        eprintln!("{said}");
    }
    Ok(())
}

pub fn command(words: impl Iterator<Item = String>, setup: Option<&str>) -> i32 {
    let (options, words): (Vec<_>, Vec<_>) =
        words.partition(|word| matches!(word.as_str(), "--force" | "--watch"));
    let [file, to] = &*words else {
        eprintln!("Usage: gemma pack PROJECT FILE [--setup NAME] [--force] [--watch]");
        return 2;
    };
    remember();
    let taken = if options.iter().any(|word| word == "--force") {
        Taken::Replace
    } else {
        Taken::Refuse
    };
    let watch = options.iter().any(|word| word == "--watch");
    let made = make(file.into(), to.into(), taken, watch, setup);
    release();
    let Err(error) = made else { return 0 };
    eprintln!("gemma pack: {error}");
    1
}
