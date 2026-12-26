use super::{
    Editor,
    disk::{apart, plain},
    files::{Failure, Put},
    helper,
    parcel::amount,
    shoot::Photo,
    view::pictures::{Likeness, picture},
};
use crate::{
    export::{Trouble, name},
    keeping::{Taken, around},
    page::{self, Job, News},
    saving::develop,
};
use gemma::{Endpoint, Graph};
use gpui::{Context, Window};
use std::{
    io::{self, PipeReader, PipeWriter},
    path::PathBuf,
    sync::Arc,
};
use tempfile::TempDir;

const LOST: &str = "Gemma could not make the scene.";

pub(super) struct Web {
    pub size: u64,
    pub notes: Vec<Trouble>,
    pub likeness: Option<Likeness>,
    made: TempDir,
}

pub(super) struct Weave {
    root: PathBuf,
    graph: Graph,
    from: Endpoint,
    photo: Option<Photo>,
    room: u32,
    orders: PipeReader,
}

impl Weave {
    pub fn web(self, going: PipeWriter) -> Result<Web, String> {
        let made = tempfile::tempdir().map_err(|error| plain(error).to_string())?;
        let file = made.path().join("still.png");
        let photo = (self.photo.as_ref())
            .and_then(|photo| photo.picture.as_ref())
            .and_then(|photo| develop(photo, &file, &Taken::Refuse).ok());
        let room = (self.room, self.room);
        let likeness = photo.and_then(|(file, _)| picture(std::fs::read(file).ok()?, room));
        let job = Job {
            root: self.root,
            graph: self.graph,
            from: self.from,
            to: made.path().to_owned(),
        };
        let mut news = None;
        helper::ask("page", &job, (self.orders, going), |told| {
            news = Some(told);
        })
        .map_err(|error| plain(error).to_string())?;
        match news.ok_or(LOST)? {
            News::Ready { size, notes } => Ok(Web {
                size,
                notes,
                likeness: likeness.map(Likeness::Picture),
                made,
            }),
            News::Failed(trouble) => Err(trouble.text),
        }
    }
}

impl Editor {
    pub(super) fn pictured(&self) -> Option<Endpoint> {
        let (graph, library) = (&self.worker.snapshot.graph, &self.worker.library);
        let hangs = |kind: &str| {
            let kind = library.get(kind);
            kind.is_some_and(|kind| kind.metadata.window.is_some())
        };
        page::picture(graph, &self.worker.snapshot.interfaces, hangs).ok()?
    }

    pub(super) fn plan_web(
        &self,
        from: Endpoint,
        photo: Option<Photo>,
        room: u32,
    ) -> io::Result<(Weave, PipeWriter)> {
        let (orders, going) = io::pipe()?;
        let weave = Weave {
            root: self.worker.snapshot.project.root.clone(),
            graph: self.capture(&self.worker.snapshot.graph).graph,
            from,
            photo,
            room,
            orders,
        };
        Ok((weave, going))
    }

    pub(super) fn put_web(
        &mut self,
        web: Arc<Web>,
        put: Put,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = put.path.file_stem().unwrap_or_default();
        let own = own.to_string_lossy().into_owned();
        let (scene, size) = (own.clone(), amount(web.size));
        let leash = put.leash.clone();
        let made = apart(move || {
            let folder = around(&put.path);
            let guide = page::clash(folder, &scene).filter(|there| there.ends_with(page::GUIDE));
            if let Some(guide) = guide {
                let reason = format!("There is another {} in this folder.", name(&guide));
                return Err(Failure::Other(reason));
            }
            put.leash.held()?;
            let taken = |to: &_| Taken::agreed(put.stamp(to));
            let made = page::place(web.made.path(), Some(&scene), folder, taken);
            made.map_err(|error| put.failed(error))
        });
        self.follow_put(leash, made, window, cx, move |this, strange, window, cx| {
            let mut said = format!("Exported {own}. {size}");
            for name in &strange {
                said += "\n";
                said += name;
            }
            if let Some(order) = &mut this.wanted {
                order.laid = None;
            }
            this.hand_out(said, page::lines([&*own]), cx);
            this.answer_put(Ok(()), window, cx);
        });
    }
}
