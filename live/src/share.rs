use ashpd::{
    PortalError,
    desktop::{
        PersistMode, ResponseError,
        screencast::{
            CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
            StartCastOptions,
        },
    },
};
use futures::{FutureExt, StreamExt, channel::oneshot, executor::block_on, select};
use std::{
    fs,
    io::Write,
    os::fd::OwnedFd,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

pub const AGAIN: &str = "Choose the screen or window again.";
const NONE: &str = "This desktop cannot share a screen.";
const ENDED: &str = "The desktop stopped sharing this. Choose the screen or window again.";
const FRESH: Duration = Duration::from_secs(20);
const KEPT: usize = 200;

#[derive(Clone, serde::Deserialize, serde::Serialize)]
struct Leave {
    key: String,
    token: Option<String>,
    asked: u64,
}

pub struct Screen {
    pub remote: OwnedFd,
    pub node: u32,
    window: bool,
    token: Option<String>,
}

fn file() -> Option<PathBuf> {
    let folder = dirs::state_dir().or_else(dirs::data_local_dir)?;
    Some(folder.join("gemma/screens.json"))
}

fn leaves() -> Vec<Leave> {
    let text = file().and_then(|file| fs::read(file).ok());
    text.and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default()
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

fn write(change: impl FnOnce(&mut Vec<Leave>)) {
    let Some(file) = file() else { return };
    let mut all = leaves();
    change(&mut all);
    let late = all.len().saturating_sub(KEPT);
    let folder = file.parent().unwrap();
    let _ = fs::create_dir_all(folder);
    if let Ok(mut fresh) = NamedTempFile::new_in(folder)
        && let Ok(text) = serde_json::to_vec(&all[late..])
        && fresh.write_all(&text).is_ok()
    {
        let _ = fresh.persist(file);
    }
}

fn keep(key: &str, token: Option<String>) {
    write(|all| {
        all.retain(|leave| leave.key != key);
        all.push(Leave {
            key: key.into(),
            token,
            asked: now(),
        });
    });
}

fn forget(key: &str) {
    write(|all| all.retain(|leave| leave.key != key));
}

fn plain(error: ashpd::Error) -> String {
    match error {
        ashpd::Error::Response(ResponseError::Cancelled)
        | ashpd::Error::Portal(PortalError::Cancelled(_)) => AGAIN.into(),
        _ => NONE.into(),
    }
}

async fn open(
    token: Option<&str>,
    then: impl AsyncFnOnce(Screen) -> Result<(), String>,
) -> Result<(), String> {
    let portal = Screencast::new().await.map_err(plain)?;
    let session = portal
        .create_session(Default::default())
        .await
        .map_err(plain)?;
    let cursor = portal.available_cursor_modes().await.unwrap_or_default();
    let cursor = [CursorMode::EMBEDDED, CursorMode::HIDDEN]
        .into_iter()
        .find(|mode| cursor.contains(*mode));
    let kinds = portal.available_source_types().await.map_err(plain)?;
    let options = SelectSourcesOptions::default()
        .set_cursor_mode(cursor)
        .set_sources(kinds & (SourceType::MONITOR | SourceType::WINDOW))
        .set_multiple(false)
        .set_restore_token(token);
    let options = if portal.version() >= 4 {
        options.set_persist_mode(PersistMode::ExplicitlyRevoked)
    } else {
        options
    };
    let screen = async {
        portal.select_sources(&session, options).await?.response()?;
        let started = portal
            .start(&session, None, StartCastOptions::default())
            .await?
            .response()?;
        let stream = started.streams().first().ok_or(ashpd::Error::NoResponse)?;
        let remote = OpenPipeWireRemoteOptions::default();
        Ok(Screen {
            remote: portal.open_pipe_wire_remote(&session, remote).await?,
            node: stream.pipe_wire_node_id(),
            window: stream.source_type() == Some(SourceType::WINDOW),
            token: started.restore_token().map(str::to_owned),
        })
    };
    let mut closed = session.receive_closed().await.map_err(plain)?;
    let done = match screen.await.map_err(plain) {
        Ok(screen) => {
            let mut then = std::pin::pin!(then(screen).fuse());
            select! {
                done = then => done,
                _ = closed.next().fuse() => return Err(ENDED.into()),
            }
        }
        Err(trouble) => Err(trouble),
    };
    let _ = session.close().await;
    done
}

pub fn ask(key: &str) -> Result<String, String> {
    let mut kind = "";
    let asked = block_on(open(None, async |screen| {
        kind = if screen.window { "Window" } else { "Screen" };
        keep(key, screen.token);
        Ok(())
    }));
    asked.or_else(|trouble| {
        if trouble == AGAIN {
            Ok(())
        } else {
            Err(trouble)
        }
    })?;
    Ok(kind.into())
}

pub fn show(
    key: &str,
    end: oneshot::Receiver<()>,
    tell: impl FnOnce(Screen),
) -> Result<(), String> {
    let leave = leaves().into_iter().find(|leave| leave.key == key);
    let leave = leave.ok_or(AGAIN)?;
    if leave.token.is_none() && now().saturating_sub(leave.asked) > FRESH.as_secs() {
        return Err(AGAIN.into());
    }
    let done = block_on(open(leave.token.as_deref(), async |screen: Screen| {
        keep(key, screen.token.clone());
        tell(screen);
        let _ = end.await;
        Ok(())
    }));
    if done.as_ref().is_err_and(|trouble| trouble == ENDED) {
        forget(key);
    }
    done
}
