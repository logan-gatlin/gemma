use crate::{
    beam::{Beam, Wish},
    eye::Eye,
    shape::{Offer, best, offers, screen},
    share::{self, Screen},
};
use futures::channel::oneshot;
use pipewire::{
    self as pw,
    channel::{Sender, channel},
    context::ContextRc,
    core::{self, CoreRc},
    loop_::Timeout,
    main_loop::MainLoopRc,
    node::{Node, NodeListener},
    properties::{PropertiesBox, properties},
    registry::{self, GlobalObject, RegistryRc},
    spa::{param::ParamType, pod::deserialize::PodDeserializer, utils::result::AsyncSeq},
    types::ObjectType,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    fs::File,
    io::{BufRead, BufReader, Write},
    mem::take,
    os::fd::FromRawFd,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_secs(2);
const CUT: usize = 31;
const SILENT: &str = "PipeWire is not running on this computer.";

pub enum Word {
    Order(String),
    End,
    Screen(u64, Screen),
    Over(u64, String),
}

pub enum Event {
    Word(Word),
    Node(GlobalObject<PropertiesBox>),
    Gone(u32),
    Offers(u64, Vec<Offer>),
    Done(AsyncSeq),
    Broken,
    Lost(u64),
}

#[derive(Clone, Default)]
pub struct Mail(Rc<RefCell<VecDeque<Event>>>);

impl Mail {
    pub fn put(&self, event: Event) {
        self.0.borrow_mut().push_back(event);
    }

    fn next(&self) -> Option<Event> {
        self.0.borrow_mut().pop_front()
    }
}

#[derive(Clone)]
pub struct Line {
    pub live: u64,
    pipe: Rc<File>,
    pub ring: Rc<File>,
}

impl Line {
    pub fn say(&self, mut news: Value) {
        news["live"] = self.live.into();
        let _ = (&*self.pipe).write_all(format!("{news}\n").as_bytes());
    }
}

struct Link {
    _registry: registry::Listener,
    _core: core::Listener,
    registry: RegistryRc,
    core: CoreRc,
    first: Option<AsyncSeq>,
    known: bool,
    nodes: BTreeMap<u32, GlobalObject<PropertiesBox>>,
}

enum Step {
    Away,
    Asking {
        _listener: NodeListener,
        _node: Node,
        node: u32,
        offers: Vec<Offer>,
        done: AsyncSeq,
    },
    Open {
        eye: Eye,
        node: u32,
    },
    Shared {
        eye: Option<(Eye, CoreRc)>,
        _end: oneshot::Sender<()>,
    },
    Again(Instant),
    Over,
}

struct View {
    line: Line,
    device: String,
    step: Step,
    told: String,
}

impl View {
    fn fail(&mut self, trouble: &str) {
        if self.told != trouble {
            self.line.say(json!({ "error": trouble }));
            trouble.clone_into(&mut self.told);
        }
    }
}

fn title(name: &str) -> &str {
    let name = ["(V4L2)", "(libcamera)"]
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .unwrap_or(name)
        .trim();
    let Some((start, rest)) = name.split_once(": ") else {
        return name;
    };
    let whole = match rest.rsplit_once(' ') {
        Some((whole, _)) if name.len() == CUT => whole,
        _ => rest,
    };
    if start.starts_with(whole) {
        start
    } else {
        name
    }
}

fn numbered(mut names: Vec<(&str, &str, u32)>) -> Vec<(String, u32)> {
    names.sort_unstable();
    let mut all: Vec<(String, u32)> = vec![];
    for (i, (title, _, id)) in names.iter().enumerate() {
        let twins = names[..i].iter().rev();
        let twins = twins.take_while(|other| other.0 == *title).count();
        let name = match twins {
            0 => (*title).to_owned(),
            _ => format!("{title} {}", twins + 1),
        };
        all.push((name, *id));
    }
    all
}

impl Link {
    fn new(context: &ContextRc, mail: &Mail) -> Result<Self, pw::Error> {
        let core = context.connect_rc(None)?;
        let registry = core.get_registry_rc()?;
        let (done, error, more, less) = (mail.clone(), mail.clone(), mail.clone(), mail.clone());
        let heard = core
            .add_listener_local()
            .done(move |_, seq| done.put(Event::Done(seq)))
            .error(move |id, _, result, _| {
                if id == 0 && result == -libc::EPIPE {
                    error.put(Event::Broken);
                }
            })
            .register();
        let seen = registry
            .add_listener_local()
            .global(move |object| {
                let class = object.props.and_then(|props| props.get("media.class"));
                if object.type_ == ObjectType::Node && class == Some("Video/Source") {
                    more.put(Event::Node(object.to_owned()));
                }
            })
            .global_remove(move |id| less.put(Event::Gone(id)))
            .register();
        let first = Some(core.sync(0)?);
        Ok(Self {
            _registry: seen,
            _core: heard,
            registry,
            core,
            first,
            known: false,
            nodes: BTreeMap::new(),
        })
    }

    fn names(&self) -> Vec<(String, u32)> {
        let names = self.nodes.values().map(|node| {
            let word = |key| node.props.as_ref().and_then(|props| props.get(key));
            let name = word("node.name").unwrap_or_default();
            let described = word("node.description").unwrap_or(name);
            (title(described), name, node.id)
        });
        numbered(names.collect())
    }

    fn ask(&self, view: &View, node: u32, mail: &Mail) -> Result<Step, pw::Error> {
        let bound: Node = self.registry.bind(&self.nodes[&node])?;
        let (live, mail) = (view.line.live, mail.clone());
        let listener = bound
            .add_listener_local()
            .param(move |_, _, _, _, param| {
                let value =
                    param.map(|param| PodDeserializer::deserialize_any_from(param.as_bytes()));
                if let Some(Ok((_, value))) = value {
                    mail.put(Event::Offers(live, offers(&value)));
                }
            })
            .register();
        bound.enum_params(0, Some(ParamType::EnumFormat), 0, u32::MAX);
        Ok(Step::Asking {
            done: self.core.sync(0)?,
            _listener: listener,
            _node: bound,
            node,
            offers: vec![],
        })
    }
}

struct Cast {
    line: Line,
    wish: Wish,
    beam: Option<Beam>,
    again: Instant,
    told: Option<&'static str>,
}

impl Cast {
    fn light(&mut self, link: Option<&Link>, mail: &Mail) {
        let now = Instant::now();
        if let Some(beam) = &self.beam {
            beam.nudge();
        } else if now >= self.again {
            self.again = now + PAUSE;
            let core = link.map(|link| &link.core);
            self.beam =
                core.and_then(|core| Beam::open(core, &self.wish, self.line.clone(), mail).ok());
            let news = if self.beam.is_some() { "" } else { SILENT };
            if self.told != Some(news) {
                self.told = Some(news);
                self.line.say(json!({ "error": news }));
            }
        }
    }

    fn patience(&self) -> Option<Duration> {
        match &self.beam {
            Some(beam) => beam.patience(),
            None => Some(PAUSE / 4),
        }
    }
}

struct Desk {
    views: BTreeMap<u64, View>,
    casts: BTreeMap<u64, Cast>,
    link: Option<Link>,
    retry: Instant,
    context: ContextRc,
    mail: Mail,
    pipe: Rc<File>,
    ring: Rc<File>,
    post: Sender<Word>,
}

fn camera() -> PropertiesBox {
    properties! {
        *pw::keys::MEDIA_TYPE => "Video",
        *pw::keys::MEDIA_CATEGORY => "Capture",
        *pw::keys::MEDIA_ROLE => "Camera",
        "node.dont-reconnect" => "true",
        "node.dont-fallback" => "true",
    }
}

impl Desk {
    fn link(&mut self) {
        let idle = self.views.is_empty() && self.casts.is_empty();
        if self.link.is_none() && !idle && Instant::now() >= self.retry {
            self.retry = Instant::now() + PAUSE;
            self.link = Link::new(&self.context, &self.mail).ok();
        }
    }

    fn look(&mut self) {
        self.link();
        for cast in self.casts.values_mut() {
            cast.light(self.link.as_ref(), &self.mail);
        }
        let now = Instant::now();
        let names = self
            .link
            .as_ref()
            .filter(|link| link.known)
            .map(Link::names);
        for view in self.views.values_mut() {
            match view.step {
                Step::Away => {}
                Step::Again(at) if at <= now => {}
                _ => continue,
            }
            let Some(link) = &self.link else {
                view.fail(SILENT);
                continue;
            };
            let Some(names) = &names else { continue };
            let Some((_, node)) = names.iter().find(|(name, _)| *name == view.device) else {
                view.step = Step::Away;
                view.fail(&format!("{} is not connected.", view.device));
                continue;
            };
            view.step = link
                .ask(view, *node, &self.mail)
                .unwrap_or(Step::Again(now + PAUSE));
        }
    }

    fn order(&mut self, order: &str) {
        let order: Value = serde_json::from_str(order).unwrap_or_default();
        let Some(live) = order["live"].as_u64() else {
            return;
        };
        let line = Line {
            live,
            pipe: self.pipe.clone(),
            ring: self.ring.clone(),
        };
        if let Ok(wish) = Wish::deserialize(&order["open"]) {
            if let Some(cast) = self.casts.get_mut(&live)
                && cast.wish.name == wish.name
            {
                if let Some(beam) = &cast.beam {
                    beam.resize(&wish);
                }
                cast.wish = wish;
                return;
            }
            let cast = Cast {
                line,
                wish,
                beam: None,
                again: Instant::now(),
                told: None,
            };
            self.casts.insert(live, cast);
        } else if let Some(cast) = self.casts.get(&live) {
            if order.get("close").is_some() {
                self.casts.remove(&live);
            } else if let Some(beam) = &cast.beam {
                beam.hear(&order);
            }
        } else if let Some(device) = order["open"].as_str() {
            let key = device
                .split_once('#')
                .filter(|(kind, _)| matches!(*kind, "Screen" | "Window"));
            let step = match key {
                Some((_, key)) => self.share(live, key.into()),
                None => Step::Away,
            };
            let view = View {
                line,
                device: device.into(),
                step,
                told: String::new(),
            };
            self.views.insert(live, view);
        } else if order.get("close").is_some() {
            self.views.remove(&live);
        } else if let Some(View {
            step:
                Step::Open { eye, .. }
                | Step::Shared {
                    eye: Some((eye, _)),
                    ..
                },
            ..
        }) = self.views.get(&live)
        {
            eye.next();
        }
    }

    fn share(&self, live: u64, key: String) -> Step {
        let (end, ended) = oneshot::channel();
        let post = self.post.clone();
        thread::spawn(move || {
            let shown = share::show(&key, ended, |screen| {
                let _ = post.send(Word::Screen(live, screen));
            });
            if let Err(trouble) = shown {
                let _ = post.send(Word::Over(live, trouble));
            }
        });
        Step::Shared {
            eye: None,
            _end: end,
        }
    }

    fn word(&mut self, word: Word) -> bool {
        match word {
            Word::End => return false,
            Word::Order(order) => self.order(&order),
            Word::Over(live, trouble) => {
                if let Some(view) = self.views.get_mut(&live) {
                    view.step = Step::Over;
                    view.fail(&trouble);
                }
            }
            Word::Screen(live, shared) => {
                let Some(view) = self.views.get_mut(&live) else {
                    return true;
                };
                let Step::Shared { eye, .. } = &mut view.step else {
                    return true;
                };
                let line = view.line.clone();
                let opened = self
                    .context
                    .connect_fd_rc(shared.remote, None)
                    .and_then(|core| {
                        let words = properties! {
                            *pw::keys::MEDIA_TYPE => "Video",
                            *pw::keys::MEDIA_CATEGORY => "Capture",
                            *pw::keys::MEDIA_ROLE => "Screen",
                        };
                        let node = Some(shared.node);
                        let eye = Eye::open(&core, words, node, &screen(), line, &self.mail)?;
                        Ok((eye, core))
                    });
                match opened {
                    Ok(opened) => *eye = Some(opened),
                    Err(_) => {
                        view.step = Step::Over;
                        view.fail(share::AGAIN);
                    }
                }
            }
        }
        true
    }

    fn done(&mut self, seq: AsyncSeq) {
        let Some(link) = &mut self.link else { return };
        if link.first == Some(seq) {
            link.known = true;
        }
        for view in self.views.values_mut() {
            let Step::Asking {
                node, offers, done, ..
            } = &mut view.step
            else {
                continue;
            };
            if *done != seq {
                continue;
            }
            let (node, offers) = (*node, take(offers));
            let (Some(offer), Some(object)) = (best(&offers), link.nodes.get(&node)) else {
                view.step = Step::Again(Instant::now() + PAUSE);
                view.fail(&format!("{} has no picture Gemma can read.", view.device));
                continue;
            };
            let mut words = camera();
            let name = |key| object.props.as_ref().and_then(|props| props.get(key));
            if let Some(serial) = name("object.serial") {
                words.insert("target.object", serial);
            }
            let line = view.line.clone();
            let eye = Eye::open(&link.core, words, None, &offer.pod(), line, &self.mail);
            view.step = match eye {
                Ok(eye) => Step::Open { eye, node },
                Err(_) => Step::Again(Instant::now() + PAUSE),
            };
            view.told.clear();
        }
    }

    fn hear(&mut self, event: Event) -> bool {
        match event {
            Event::Word(word) => return self.word(word),
            Event::Node(node) => {
                if let Some(link) = &mut self.link {
                    link.nodes.insert(node.id, node);
                }
            }
            Event::Gone(id) => {
                if let Some(link) = &mut self.link {
                    link.nodes.remove(&id);
                }
                for view in self.views.values_mut() {
                    if let Step::Open { node, .. } | Step::Asking { node, .. } = view.step
                        && node == id
                    {
                        view.step = Step::Away;
                    }
                }
            }
            Event::Offers(live, more) => {
                if let Some(View {
                    step: Step::Asking { offers, .. },
                    ..
                }) = self.views.get_mut(&live)
                {
                    offers.extend(more);
                }
            }
            Event::Done(seq) => self.done(seq),
            Event::Broken => {
                for view in self.views.values_mut() {
                    if matches!(view.step, Step::Open { .. } | Step::Asking { .. }) {
                        view.step = Step::Away;
                    }
                }
                for cast in self.casts.values_mut() {
                    (cast.beam, cast.again) = (None, Instant::now());
                }
                self.link = None;
            }
            Event::Lost(live) => {
                if let Some(cast) = self.casts.get_mut(&live) {
                    cast.beam = None;
                }
                let Some(view) = self.views.get_mut(&live) else {
                    return true;
                };
                match view.step {
                    Step::Open { .. } => {
                        view.step = Step::Again(Instant::now() + PAUSE);
                        view.fail(&format!("{} cannot be opened now.", view.device));
                    }
                    Step::Shared { .. } => {
                        view.step = Step::Over;
                        view.fail(share::AGAIN);
                    }
                    _ => {}
                }
            }
        }
        true
    }

    fn patience(&self) -> Timeout {
        let waits = self.views.values().any(|view| match view.step {
            Step::Again(_) => true,
            Step::Away => self.link.is_none(),
            _ => false,
        });
        let casts = self.casts.values().filter_map(Cast::patience);
        let waits = casts.chain(waits.then_some(PAUSE / 4)).min();
        waits.map_or(Timeout::Infinite, Timeout::Finite)
    }
}

pub fn serve() {
    let _stage = gemma_shared::perform();
    pw::init();
    let main = MainLoopRc::new(None).expect("a loop");
    let context = ContextRc::new(&main, None).expect("a context");
    let mail = Mail::default();
    let (post, letters) = channel();
    let inbox = mail.clone();
    let _letters = letters.attach(main.loop_(), move |word| inbox.put(Event::Word(word)));
    let [pipe, ring] = [3, 4].map(|file| unsafe { File::from_raw_fd(file) });
    let orders = pipe.try_clone().expect("the engine's line");
    let sender = post.clone();
    thread::spawn(move || {
        for order in BufReader::new(orders).lines() {
            let Ok(order) = order else { break };
            let _ = sender.send(Word::Order(order));
        }
        let _ = sender.send(Word::End);
    });
    let mut desk = Desk {
        views: BTreeMap::new(),
        casts: BTreeMap::new(),
        link: None,
        retry: Instant::now(),
        context,
        mail: mail.clone(),
        pipe: Rc::new(pipe),
        ring: Rc::new(ring),
        post,
    };
    loop {
        main.loop_().iterate(desk.patience());
        while let Some(event) = mail.next() {
            if !desk.hear(event) {
                return;
            }
        }
        desk.look();
    }
}

pub fn cameras() -> Result<Vec<String>, String> {
    pw::init();
    let main = MainLoopRc::new(None).map_err(|_| SILENT)?;
    let context = ContextRc::new(&main, None).map_err(|_| SILENT)?;
    let mail = Mail::default();
    let mut link = Link::new(&context, &mail).map_err(|_| SILENT)?;
    let end = Instant::now() + PAUSE;
    while Instant::now() < end {
        main.loop_().iterate(Timeout::Finite(PAUSE / 4));
        while let Some(event) = mail.next() {
            match event {
                Event::Node(node) => _ = link.nodes.insert(node.id, node),
                Event::Done(_) => {
                    return Ok(link.names().into_iter().map(|(name, _)| name).collect());
                }
                _ => {}
            }
        }
    }
    Err(SILENT.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_is_named_once() {
        assert_eq!(
            title("Integrated Webcam: Integrated C"),
            "Integrated Webcam"
        );
        assert_eq!(title("USB Camera: USB Camera"), "USB Camera");
        assert_eq!(title("BRIO: 4K Stream (V4L2)"), "BRIO: 4K Stream");
        let twins = vec![("Cam", "b", 2), ("Cam", "a", 9), ("Ant", "c", 1)];
        let names = [("Ant", 1), ("Cam", 9), ("Cam 2", 2)];
        assert_eq!(numbered(twins), names.map(|(name, id)| (name.into(), id)));
    }
}
