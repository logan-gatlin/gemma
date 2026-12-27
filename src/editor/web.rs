use super::{
    Editor,
    disk::apart,
    files::{Failure, Put, There},
    helper,
    parcel::amount,
    shoot::Photo,
    view::pictures::{Likeness, developed},
};
use crate::{
    export::Trouble,
    keeping::around,
    page::{self, Job, News},
};
use gemma::{Endpoint, Graph};
use gpui::{Context, Window};
use std::{
    collections::BTreeSet,
    io::{self, PipeWriter},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError, Weak},
};
use tempfile::TempDir;

const LOST: &str = "Gemma could not make the scene.";

fn lost() -> Failure {
    Failure::Other(LOST.into())
}

pub(super) type Leash = OnceLock<PipeWriter>;

pub(super) struct Web {
    pub plan: Arc<Weave>,
    pub left: BTreeSet<String>,
    pub size: u64,
    pub notes: Vec<Trouble>,
    pub likeness: Option<Likeness>,
    made: Option<TempDir>,
    pending: Mutex<Option<(PathBuf, page::Files)>>,
}

impl Web {
    pub fn found(&self, path: &Path) -> io::Result<There> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((goal, files)) = pending.as_ref()
            && goal == path
            && files.current()?
        {
            return Ok(files.found());
        }
        let made = self.made.as_ref().ok_or_else(|| io::Error::other(LOST))?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let files = page::files(made.path(), [(page::WHOLE, name.as_ref())], around(path))?;
        let found = files.found();
        *pending = Some((path.to_owned(), files));
        Ok(found)
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        let made = self.made.take();
        drop(apart(move || drop(made)));
    }
}

pub(super) struct Weave {
    pub kept: Vec<gemma::Kept>,
    root: PathBuf,
    graph: Graph,
    from: Endpoint,
    photo: Option<Photo>,
    room: u32,
}

impl Weave {
    pub fn web(
        self: Arc<Self>,
        leash: &Weak<Leash>,
        left: BTreeSet<String>,
    ) -> Result<Web, String> {
        self.woven(leash, left).map_err(|failure| match failure {
            Failure::Other(reason) => reason,
            _ => LOST.into(),
        })
    }

    fn woven(self: Arc<Self>, leash: &Weak<Leash>, left: BTreeSet<String>) -> Result<Web, Failure> {
        let made = tempfile::tempdir()?;
        let (orders, going) = io::pipe()?;
        let _ = leash.upgrade().ok_or_else(lost)?.set(going.try_clone()?);
        let paper = self
            .photo
            .as_ref()
            .and_then(|photo| photo.picture.as_ref())
            .and_then(|photo| {
                image::RgbaImage::from_raw(photo.width, photo.height, photo.pixels.clone())
            })
            .map(image::DynamicImage::from);
        let room = (self.room, self.room);
        let likeness = paper.as_ref().map(|paper| {
            let side = 2 * self.room;
            developed(paper.thumbnail(side, side), room)
        });
        let still = paper
            .map(|paper| page::still_of(paper, made.path()))
            .transpose()
            .map_err(|error| Failure::Other(error.to_string()))?;
        let job = Job {
            root: self.root.clone(),
            graph: self.graph.clone(),
            from: self.from.clone(),
            to: made.path().to_owned(),
            still,
            kept: self
                .kept
                .iter()
                .filter(|(name, _, _)| !left.contains(name))
                .cloned()
                .collect(),
        };
        let mut news = None;
        helper::ask("page", &job, (orders, going), |told| news = Some(told))?;
        match news.ok_or_else(lost)? {
            News::Ready { size, notes } => Ok(Web {
                plan: self,
                left,
                size,
                notes,
                likeness: likeness.map(Likeness::Picture),
                made: Some(made),
                pending: Mutex::default(),
            }),
            News::Failed(trouble) => Err(Failure::Other(trouble.text)),
        }
    }
}

impl Editor {
    pub(super) fn pictured(&self) -> Option<Endpoint> {
        let snapshot = &self.worker.snapshot;
        page::picture(&snapshot.graph, &snapshot.interfaces).ok()?
    }

    pub(super) fn plan_web(
        &self,
        from: Endpoint,
        photo: Option<Photo>,
        room: u32,
    ) -> impl FnOnce(&Weak<Leash>) -> Result<Web, String> + Send + use<> {
        let root = self.worker.snapshot.project.root.clone();
        let graph = self.capture(&self.worker.snapshot.graph).graph;
        let inventory = self.worker.ask(|live| live.inventory().map(page::cached));
        move |leash| {
            let kept = inventory
                .recv()
                .map_err(|_| LOST)?
                .map_err(|e| e.to_string())?;
            Arc::new(Weave {
                root,
                graph,
                from,
                photo,
                room,
                kept,
            })
            .web(leash, BTreeSet::new())
        }
    }

    pub(super) fn put_web(
        &mut self,
        web: Arc<Web>,
        put: Put,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = put
            .path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let size = amount(web.size);
        let leash = put.leash.clone();
        let made = apart(move || {
            let pending = web
                .pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            let (_, files) = pending
                .filter(|(path, _)| *path == put.path)
                .ok_or_else(lost)?;
            files
                .place(&put.agreed, || put.leash.held())
                .map_err(|error| put.failed(error))
        });
        self.follow_put(leash, made, window, cx, move |this, notes, window, cx| {
            let mut said = format!("Exported {own}. {size}");
            for note in notes {
                said += "\n";
                said += &note;
            }
            if let Some(order) = &mut this.wanted {
                order.laid = None;
            }
            this.hand_out(said, page::lines([&*own]), cx);
            this.answer_put(Ok(()), window, cx);
        });
    }
}
