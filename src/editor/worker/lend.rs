use super::{
    Edited, Job, Painter, Reply, heed, line, listen,
    play::{Show, heed_signs},
    serve, wake,
};
use crate::{
    editor::{playback::Playback, release, remember, windows::Windows, workspace::Revision},
    peers::{Ferry, Lender, Order, PORT, READS, Update, depot, forget, place},
};
use futures::{StreamExt as _, channel::mpsc as asynchronous, executor::block_on};
use gemma::devices::Devices;
use gemma_start::LIBRARY;
use smol::channel::Sender;
use std::{
    io::{self, BufRead as _},
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread::{self, JoinHandle},
    time::Instant,
};

enum Event {
    Order(Order),
    Reply(usize, Box<Reply>),
    Line(String),
}

struct Stage {
    ferry: Ferry,
    lender: Lender,
    events: mpsc::Sender<Event>,
    number: usize,
    show: Option<Running>,
    prepared: Option<Show>,
}

struct Running {
    interrupt: gemma::Interrupt,
    jobs: Arc<mpsc::Sender<Job>>,
    devices: Devices,
    windows: Windows,
    thread: JoinHandle<()>,
}

impl Stage {
    fn fault(&self, fault: Option<String>) {
        if let Some(fault) = &fault {
            eprintln!("gemma lend: {fault}");
        }
        self.lender.report(|report| report.trouble = fault);
    }

    fn open(&mut self, file: PathBuf, update: Update) {
        let prepared = self.prepared.take();
        let Show {
            mut doc,
            catalog,
            paths,
        } = match prepared.map_or_else(|| Show::open(file, "lend", None), Ok) {
            Ok(show) => show,
            Err(error) => {
                let _ = update.applied.try_send(Err(error.to_string()));
                return self.fault(Some(error.to_string()));
            }
        };
        self.end();
        self.fault(None);
        let (devices, windows) = (Devices::new(true), Windows::new(true));
        self.number += 1;
        let (jobs, requests) = line();
        heed(&devices, &windows, &jobs);
        let interrupt = doc.live.interrupt_handle();
        listen(&interrupt, &jobs);
        self.ferry.on_news(wake(&jobs, || Job::Ferry));
        doc.windows = windows.clone();
        let mut clock = Playback::new(Instant::now());
        clock.alone = Some("lend");
        clock.devices = Some(devices.clone());
        clock.ferry = self.ferry.clone();
        clock.lender = Some(self.lender.clone());
        clock.apply(update);
        let (replies, mut news) = asynchronous::unbounded();
        let (events, number) = (self.events.clone(), self.number);
        thread::spawn(move || {
            while let Some(reply) = block_on(news.next()) {
                if events.send(Event::Reply(number, Box::new(reply))).is_err() {
                    return;
                }
            }
        });
        let thread = thread::spawn(move || {
            let painter = Painter::default();
            serve(doc, catalog, paths, &requests, &replies, clock, painter);
        });
        self.show = Some(Running {
            interrupt,
            jobs,
            devices,
            windows,
            thread,
        });
    }

    fn receive(&mut self, reply: Reply) {
        let Some(show) = &mut self.show else { return };
        match reply {
            Reply::Edited(Edited {
                replacement: Some(next),
                ..
            }) => {
                listen(&next.interrupt, &next.jobs);
                show.interrupt = next.interrupt;
                show.jobs = next.jobs;
            }
            Reply::Edited(Edited {
                error: Some(error), ..
            }) => self.fault(Some(String::from(error))),
            Reply::RestoreFailed(error) | Reply::ReloadStatus(Some(error)) => {
                self.fault(Some(error));
            }
            Reply::ReloadAgain(checks) => drop(show.jobs.send(Job::Reload(checks))),
            Reply::SourcesChanged(checks) => drop(show.jobs.send(Job::Reload(checks))),
            _ => {}
        }
    }

    fn end(&mut self) {
        self.prepared = None;
        if let Some(show) = self.show.take() {
            show.interrupt.end();
            drop(show.jobs);
            let _ = show.thread.join();
            show.windows.close();
            show.devices.play(false);
        }
    }
}

fn hears_lines(events: mpsc::Sender<Event>) {
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if events.send(Event::Line(line)).is_err() {
                return;
            }
        }
    });
}

fn settle(root: &Path) -> io::Result<()> {
    std::fs::create_dir_all(root.join(LIBRARY))?;
    let reads = root.join(READS);
    if !reads.exists() {
        std::fs::write(&reads, "{}")?;
    }
    unsafe {
        std::env::set_var("GEMMA_LIBRARY", root.join(LIBRARY));
        std::env::set_var("GEMMA_READS", reads);
        std::env::set_var("GEMMA_LENT_CACHE", root.join(gemma_start::CACHE));
    }
    Ok(())
}

fn run(on: SocketAddr, setup: Option<&str>, resume: bool) -> Result<(), String> {
    let root = depot().ok_or("There is no folder for lent projects.")?;
    settle(&root.join("live")).map_err(|error| error.to_string())?;
    remember();
    heed_signs();
    let _stage = gemma_shared::perform();
    let (events, news) = mpsc::channel();
    let (ferry, orders) = (Ferry::default(), events.clone());
    let tell = move |order| drop(orders.send(Event::Order(order)));
    let (lender, on) = Lender::open(on, setup.map(str::to_owned), resume, ferry.clone(), tell)?;
    hears_lines(events.clone());
    println!("{} can now be lent, at {on}.", lender.name());
    println!(
        "In Gemma on another computer, choose this one in Setups or on a group that runs by itself."
    );
    if !resume {
        println!("Use gemma lend --resume to start a kept show again when this command restarts.");
    }
    let mut stage = Stage {
        ferry,
        lender,
        events,
        number: 0,
        show: None,
        prepared: None,
    };
    let mut asked: Option<Sender<bool>> = None;
    for event in news {
        match event {
            Event::Order(Order::Play(press)) => {
                if let Some(show) = &stage.show {
                    let _ = show.jobs.send(Job::Play(press));
                }
            }
            Event::Order(Order::Look(ask)) => {
                if let Some(show) = &stage.show {
                    let _ = show.jobs.send(Job::Ask(ask));
                }
            }
            Event::Order(Order::Ask {
                name,
                digits,
                answer,
            }) => {
                println!("\n{name} wants to run its projects on this computer, now and later.");
                println!("\n    {digits}\n\nDoes {name} show the same number? (y/n)");
                asked = Some(answer);
            }
            Event::Order(Order::Nevermind) => {
                asked = None;
                println!("It has gone.");
            }
            Event::Line(line) => {
                let Some(answer) = asked.take() else { continue };
                let yes = line.trim().eq_ignore_ascii_case("y");
                println!("{}", if yes { "Allowed." } else { "Not allowed." });
                let _ = answer.try_send(yes);
            }
            Event::Order(Order::Prepare { file, ready }) => {
                let result = Show::open(file, "lend", None)
                    .map(|show| {
                        stage.prepared = Some(show);
                    })
                    .map_err(|e| e.to_string());
                let _ = ready.try_send(result);
            }
            Event::Order(Order::Cancel) => stage.prepared = None,
            Event::Order(Order::Show {
                by,
                file,
                text,
                anew,
                update,
            }) => {
                let revision = Revision::scene(text);
                match &stage.show {
                    Some(show) if !anew => {
                        let _ = show
                            .jobs
                            .send(Job::Restore(revision, Some(file), Some(update)));
                    }
                    _ => {
                        println!("Runs a part of a project of {by}.");
                        stage.open(file, update);
                    }
                }
            }
            Event::Order(Order::Freeze(freeze)) => {
                if let Some(show) = &stage.show {
                    let _ = show.jobs.send(Job::Freeze(freeze));
                }
            }
            Event::Order(Order::Fault(fault)) => stage.fault(Some(fault)),
            Event::Order(Order::Lost(by)) => {
                println!("{by} is gone. What runs here goes on.");
            }
            Event::Order(Order::Back(by)) => println!("{by} is back."),
            Event::Order(Order::End(done)) => {
                stage.end();
                let _ = done.try_send(());
                println!("Over. This computer is free again.");
            }
            Event::Reply(number, reply) if number == stage.number => stage.receive(*reply),
            Event::Reply(..) => {}
        }
    }
    Ok(())
}

pub fn command(words: impl Iterator<Item = String>, setup: Option<&str>) -> i32 {
    let mut resume = false;
    let mut args = words.filter(|word| word != "--resume" || std::mem::replace(&mut resume, true));
    let (first, rest) = (args.next(), args.next());
    let on = match (first.as_deref(), rest) {
        (Some("--forget"), None) if !resume => {
            return match forget() {
                Ok(names) if names.is_empty() => {
                    println!("No other computer was allowed.");
                    0
                }
                Ok(names) => {
                    println!("No longer allowed: {}.", names.join(", "));
                    0
                }
                Err(error) => {
                    eprintln!("gemma lend: {error}");
                    1
                }
            };
        }
        (None, None) => Some((Ipv4Addr::UNSPECIFIED, PORT).into()),
        (Some(text), None) if !text.starts_with('-') => place(text),
        _ => None,
    };
    let Some(on) = on else {
        eprintln!("Usage: gemma lend [ADDRESS[:PORT]] [--setup NAME] [--resume] | --forget");
        return 2;
    };
    let ended = run(on, setup, resume);
    release();
    match ended {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("gemma lend: {error}");
            1
        }
    }
}
