use crate::{
    export::{Trouble, plainly},
    saving::Failure,
};
use gemma::Interrupt;
use gemma_shared::system;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    io::{self, BufRead as _, BufReader, PipeReader, PipeWriter, Write as _},
    process::{Child, Command, Stdio},
    thread,
};

pub fn start<News: DeserializeOwned>(
    words: &[&str],
    orders: Stdio,
) -> io::Result<(Child, impl Iterator<Item = io::Result<News>>)> {
    let mut command = Command::new(system::own()?);
    if !gemma_start::watch::watching() {
        system::group_apart(&mut command);
    }
    command.args(words).stdin(orders);
    let mut helper = command.stdout(Stdio::piped()).spawn()?;
    let news = helper.stdout.take().map(BufReader::new);
    let news = news.into_iter().flat_map(|news| news.lines());
    let news = news.map(|line| Ok(serde_json::from_str(&line?)?));
    Ok((helper, news))
}

pub fn ask<News: DeserializeOwned>(
    word: &str,
    job: &impl Serialize,
    (orders, mut going): (PipeReader, PipeWriter),
    mut hear: impl FnMut(News),
) -> io::Result<()> {
    let words = [word, "-"];
    let (mut maker, news) = start(&words, orders.into())?;
    let mut job = serde_json::to_vec(job)?;
    job.push(b'\n');
    going.write_all(&job)?;
    drop(going);
    for news in news {
        hear(news?);
    }
    maker.wait().map(drop)
}

pub fn tell(news: impl Serialize) {
    let mut out = io::stdout().lock();
    let _ = serde_json::to_writer(&mut out, &news);
    let _ = out.write_all(b"\n");
}

pub fn serve<Job: DeserializeOwned, News: Serialize>(
    work: impl FnOnce(Job, &Interrupt) -> Result<News, Failure>,
    failed: impl FnOnce(Trouble) -> News,
) {
    let _stage = gemma_shared::perform();
    let mut job = String::new();
    let asked = io::stdin().read_line(&mut job);
    let stop = Interrupt::default();
    let ends = stop.clone();
    thread::spawn(move || {
        let _ = io::copy(&mut io::stdin(), &mut io::sink());
        ends.end();
    });
    system::step_back(10);
    let made = asked.map_err(Failure::from);
    let made = made.and_then(|_| work(serde_json::from_str(&job)?, &stop));
    tell(made.unwrap_or_else(|error| failed(plainly(error))));
}
