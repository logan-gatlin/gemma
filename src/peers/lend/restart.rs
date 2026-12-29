use super::{Lease, Lender, Order, Update, guests, lock};
use crate::peers::{
    Key,
    book::write,
    direct::Peer,
    ferry::Lead,
    goods::{Package, depot},
    pump::Port,
    wire::{Memories, Playing, Version, hash},
};
use serde::{Deserialize, Serialize};
use smol::channel::bounded;
use std::{
    collections::BTreeSet,
    fs, io,
    path::PathBuf,
    sync::Arc,
    time::{Instant, SystemTime},
};

#[derive(Deserialize, Serialize)]
struct Kept {
    #[serde(skip_serializing_if = "Option::is_none")]
    share: Option<Arc<super::watch::Show>>,
    key: Key,
    title: String,
    project: String,
    version: Version,
    package: Package,
    restart: bool,
    saved: SystemTime,
    playing: Box<Playing>,
    groups: BTreeSet<String>,
    peers: Vec<Peer>,
}

#[derive(Deserialize, Serialize, Default)]
pub(super) struct Receipt {
    pub number: u64,
    pub memories: Option<Memories>,
}

fn path() -> io::Result<PathBuf> {
    Ok(depot().ok_or(io::ErrorKind::NotFound)?.join("show.json"))
}

pub(super) fn clear() -> io::Result<()> {
    match fs::remove_file(path()?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

pub(super) fn receipt(key: Key, project: &str) -> io::Result<PathBuf> {
    let id = hash(&serde_json::to_vec(&(key, project))?);
    Ok(depot()
        .ok_or(io::ErrorKind::NotFound)?
        .join("returned")
        .join(id))
}

impl Receipt {
    pub fn retry(self, number: u64, running: u64) -> Result<Option<Self>, String> {
        if number <= running || number < self.number {
            return Err("This move has been superseded.".into());
        }
        Ok((self.number == number).then_some(self))
    }

    pub fn read(path: &std::path::Path) -> io::Result<Self> {
        gemma_shared::record(path)
    }

    pub fn save(&self, path: PathBuf) -> io::Result<()> {
        write(path, self)
    }
}

impl Lender {
    pub(super) fn checkpoint(&self) -> bool {
        let current = lock(&self.0.lease);
        current.as_ref().is_none_or(|lease| {
            lease.ending
                || lease.running.is_none()
                || lease.installed().is_some() && self.save(lease)
        })
    }

    pub(super) fn save(&self, lease: &Lease) -> bool {
        if let Err(error) = self.write_show(lease) {
            let message = format!("Could not save the show for a restart. {error}");
            self.report(|report| {
                report.applied = 0;
                report.trouble = Some(message.clone());
            });
            (self.0.tell)(Order::Fault(message));
            return false;
        }
        true
    }

    fn write_show(&self, lease: &Lease) -> io::Result<()> {
        let (version, package) = lease.running.as_ref().unwrap();
        let Some(playing) = self.0.ferry.playing() else {
            if self.0.ferry.state().keep {
                return Err(io::Error::other("The show has no clock."));
            }
            return clear();
        };
        let peers = self.0.ferry.state().mesh.peers();
        let kept = Kept {
            share: self.0.station.latest(),
            key: lease.key,
            title: lease.title.clone(),
            project: lease.project.clone(),
            version: version.clone(),
            package: package.clone(),
            restart: self.0.resume,
            saved: SystemTime::now(),
            playing,
            groups: self.groups(),
            peers,
        };
        write(path()?, &kept)
    }

    pub(super) fn resume(&self) -> io::Result<()> {
        let path = path()?;
        if !path.try_exists()? {
            self.retain(None);
            return Ok(());
        }
        let kept: Kept = serde_json::from_slice(&fs::read(&path)?)?;
        let allowed = guests();
        let prior = Receipt::read(&receipt(kept.key, &kept.project)?)?;
        if !allowed.contains_key(&kept.key) || prior.number >= kept.version.number {
            clear()?;
            self.retain(None);
            return Ok(());
        }
        let by = &allowed[&kept.key];
        *lock(&self.0.lease) = Some(Lease {
            key: kept.key,
            title: kept.title,
            project: kept.project,
            running: None,
            saved: Some(kept.version.clone()),
            line: None,
            ending: false,
        });
        self.0.station.set(kept.share);
        self.0.station.control(None);
        if !self.0.resume || !kept.restart {
            println!(
                "The saved show will wait for its editor. Start the lender with --resume both times for automatic restart."
            );
            return Ok(());
        }
        let package = kept.package;
        let checked = Version::of(
            kept.version.number,
            &package.file,
            &package.text,
            &package.list,
            &kept.groups,
            &kept.playing.screens,
        );
        if checked != kept.version {
            return Err(io::Error::other("The saved project is damaged."));
        }
        let text = package.text.clone();
        let file = {
            let mut depot = lock(&self.0.depot);
            depot
                .show(package.file.clone(), text.clone(), self.0.setup.as_deref())
                .ok_or(io::ErrorKind::InvalidData)?
                .map_err(io::Error::other)?;
            let missing = depot
                .expect(package.list.clone())
                .ok_or(io::ErrorKind::InvalidData)?;
            if !missing.is_empty() {
                let file = package
                    .list
                    .iter()
                    .find(|g| missing.contains(&g.hash))
                    .unwrap();
                return Err(io::Error::other(format!(
                    "{} is missing or damaged. Reconnect the editor to restore it.",
                    file.to
                )));
            }
            depot.activate(&package)?
        };
        self.retain(Some(&package));
        lock(&self.0.lease).as_mut().unwrap().running = Some((kept.version.clone(), package));
        self.report(|report| {
            report.applied = kept.version.number;
            report.restart = true;
        });
        let Playing {
            session,
            owners,
            screens,
            mut beat,
        } = *kept.playing;
        if beat.running {
            beat.at += kept.saved.elapsed().unwrap_or_default().as_secs_f64() * beat.rate;
        }
        let ferry = &self.0.ferry;
        ferry.hold(Arc::new(Port::default()));
        ferry.follow(kept.groups.clone(), owners.clone());
        ferry.joined(beat.run);
        {
            let mut state = ferry.state();
            state.keep = true;
            state.session = session;
            state.solo = Some(Lead {
                run: beat.run,
                running: beat.running,
                rate: beat.rate,
                origin: beat.at,
                anchor: Instant::now(),
            });
        }
        ferry.introduce(&self.0.endpoint, self.0.own, session, kept.peers);
        println!("Resuming the saved show. The clock continues. Nodes start fresh.");
        (self.0.tell)(Order::Show {
            by: by.clone(),
            file,
            text,
            anew: true,
            update: Update {
                owners,
                groups: kept.groups,
                screens,
                beat: None,
                memories: Default::default(),
                applied: bounded(1).0,
            },
        });
        Ok(())
    }
}

#[test]
fn a_lost_reply_never_transfers_an_unsaved_or_empty_snapshot() {
    use crate::peers::book::{Claim, Transfer};
    let folder = tempfile::tempdir_in("target").unwrap();
    let outgoing = folder.path().join("out");
    let incoming = folder.path().join("back");
    let claim = Claim {
        groups: [String::new()].into(),
        nodes: ["counter".into()].into(),
    };
    let port = Port::default();
    port.run(claim.clone());
    let ticket = port.ticket();
    let memory = Memories::from([("counter".into(), serde_json::json!(41))]);
    let save = |_: &Claim, state: &Memories| {
        let transfer = Transfer {
            version: Version {
                number: 1,
                digest: "show".into(),
            },
            memories: state.clone(),
        };
        write(outgoing.clone(), &transfer).map_err(|e| e.to_string())
    };
    for _ in 0..2 {
        assert!(port.reserve(ticket, true));
        assert!(port.commit(ticket, save).is_err());
        assert!(!outgoing.exists());
    }
    port.save(memory.clone());
    assert!(port.commit(ticket, |_, _| Err("disk full".into())).is_err());
    assert_eq!(port.cancel(), Some(memory.clone()));
    assert!(port.claim().groups.is_empty());
    assert!(port.reserve(ticket, true));
    port.save(memory.clone());
    port.commit(ticket, save).unwrap();
    assert_eq!(port.claim(), claim);
    let sent: Transfer = serde_json::from_slice(&fs::read(&outgoing).unwrap()).unwrap();
    assert_eq!(sent.memories, memory);
    let final_state = Memories::from([("counter".into(), serde_json::json!(42))]);
    assert!(port.reserve(ticket, true));
    assert!(port.waiting());
    assert!(port.commit(ticket, save).is_err());
    port.save(final_state.clone());
    port.commit(ticket, save).unwrap();
    let resent: Transfer = serde_json::from_slice(&fs::read(outgoing).unwrap()).unwrap();
    assert_eq!(resent.memories, final_state);
    Receipt {
        number: 2,
        memories: Some(final_state.clone()),
    }
    .save(incoming.clone())
    .unwrap();
    for _ in 0..2 {
        let receipt = Receipt::read(&incoming)
            .unwrap()
            .retry(2, sent.version.number)
            .unwrap()
            .unwrap();
        assert_eq!(receipt.memories.as_ref(), Some(&final_state));
        assert!(receipt.retry(2, 3).is_err());
    }
}
