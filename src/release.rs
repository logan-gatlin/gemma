mod bell;
mod crash;
mod follow;
mod home;
mod needs;
mod record;
mod update;

pub use bell::{hang, rung};
pub use crash::{Crash, begin, end};
pub use follow::{Way, follow, judged, notes, opened, restart, resumes, way};
pub use home::{Removal, hold, install, licenses, remove};
pub use needs::{Note, explain};
pub use record::version_in;
pub use update::{News, start};

use semver::Version;
use std::sync::LazyLock;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn name() -> &'static str {
    word(VERSION)
}

fn word(version: &str) -> &str {
    static MINERALS: LazyLock<Vec<&str>> =
        LazyLock::new(|| serde_json::from_str(include_str!("release/minerals.json")).unwrap());
    let number = version.rsplit('.').next().unwrap_or(version);
    let mineral = number.parse().ok().and_then(|at: usize| MINERALS.get(at));
    mineral.copied().unwrap_or(number)
}

pub fn called(version: &Version) -> String {
    word(&version.to_string()).to_owned()
}

pub fn full() -> String {
    format!("Gemma {} {VERSION}", name())
}

#[test]
fn the_first_versions_keep_their_names() {
    let names = ["0.0.1", "0.0.2", "0.0.3", "0.0.300"].map(word);
    assert_eq!(names, ["Barium", "Caesium", "Dacite", "300"]);
}
