use super::{
    Editor,
    disk::{apart, plain},
    files::Failure,
    helper,
    parcel::amount,
    shoot::Photo,
    view::pictures::{Likeness, picture},
};
use crate::{
    export::{Trouble, name},
    page::{self, Job, News},
    saving::{Taken, develop},
};
use gemma::Endpoint;
use gpui::{Context, Window};
use std::{
    io::{self, PipeReader, PipeWriter, Write as _},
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
    job: Job,
    made: TempDir,
    photo: Option<Photo>,
    room: u32,
    orders: PipeReader,
}

impl Weave {
    pub fn web(mut self, going: PipeWriter) -> Result<Web, String> {
        let file = self.made.path().join("still.png");
        let photo = self.photo.take();
        let photo = photo
            .as_ref()
            .and_then(|photo| photo.as_ref().as_ref())
            .and_then(|photo| develop(photo, &file, Taken::Refuse).ok());
        self.job.still = photo;
        let shown = self.job.still.as_ref();
        let room = (self.room, self.room);
        let likeness = shown.and_then(|file| picture(std::fs::read(file).ok()?, room));
        let news = self.ask(going);
        match news.map_err(|error| plain(error).to_string())? {
            News::Ready { size, notes } => Ok(Web {
                size,
                notes,
                likeness: likeness.map(Likeness::Picture),
                made: self.made,
            }),
            News::Failed(trouble) => Err(trouble.text),
        }
    }

    fn ask(&self, mut going: PipeWriter) -> io::Result<News> {
        let orders = self.orders.try_clone()?;
        let (mut maker, mut news) = helper::start(&["page", "-"], orders.into())?;
        let mut order = serde_json::to_vec(&self.job)?;
        order.push(b'\n');
        going.write_all(&order)?;
        drop(going);
        let news = news.next().unwrap_or_else(|| Err(io::Error::other(LOST)));
        let _ = maker.wait();
        news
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

    pub(super) fn plan_web(&self, room: u32) -> Option<(Weave, PipeWriter)> {
        let order = self.wanted.as_ref()?;
        let made = tempfile::tempdir().ok()?;
        let (orders, going) = io::pipe().ok()?;
        let job = Job {
            root: self.worker.snapshot.project.root.clone(),
            graph: self.capture(&self.worker.snapshot.graph).graph,
            from: order.from.clone(),
            at: 0.,
            still: None,
            to: made.path().to_owned(),
        };
        let photo = order.photo.clone();
        let weave = Weave {
            job,
            made,
            photo,
            room,
            orders,
        };
        Some((weave, going))
    }

    pub(super) fn put_web(
        &mut self,
        web: Arc<Web>,
        path: PathBuf,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = path.file_stem().unwrap_or_default();
        let own = own.to_string_lossy().into_owned();
        let (scene, size) = (own.clone(), amount(web.size));
        let made = apart(move || {
            let folder = path.parent().unwrap_or(&path);
            match page::clash(folder, &scene) {
                Some(guide) if guide.ends_with(page::GUIDE) => {
                    let reason = format!("There is another {} in this folder.", name(&guide));
                    return Err(Failure::Other(reason));
                }
                Some(_) if !replace => return Err(Failure::Exists(path)),
                _ => {}
            }
            let made = page::place(web.made.path(), Some(&scene), folder);
            made.map_err(|error| Failure::Other(plain(error).to_string()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            let made = made.unwrap_or_else(|| Err(Failure::Other(LOST.into())));
            let _ = this.update_in(cx, |this, window, cx| {
                if let Ok(strange) = &made {
                    let mut said = format!("Exported {own}. {size}");
                    for name in strange {
                        said += "\n";
                        said += &page::old(name);
                    }
                    if let Some(order) = &mut this.wanted {
                        order.laid = None;
                    }
                    this.hand_out(said, page::lines([&*own]), cx);
                }
                this.file_bar
                    .update(cx, |bar, cx| bar.answer(made.map(drop), window, cx));
            });
        })
        .detach();
    }
}
