use serde::de::DeserializeOwned;
use std::{
    env,
    io::{self, BufRead as _, BufReader},
    process::{Child, Command, Stdio},
};

pub fn start<News: DeserializeOwned>(
    words: &[&str],
    orders: Stdio,
) -> io::Result<(Child, impl Iterator<Item = io::Result<News>>)> {
    let mut command = Command::new(if cfg!(target_os = "linux") {
        "/proc/self/exe".into()
    } else {
        env::current_exe()?
    });
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let command = command.args(words).stdin(orders);
    let mut helper = command.stdout(Stdio::piped()).spawn()?;
    let news = helper.stdout.take().map(BufReader::new);
    let news = news.into_iter().flat_map(|news| news.lines());
    let news = news.map(|line| Ok(serde_json::from_str(&line?)?));
    Ok((helper, news))
}
