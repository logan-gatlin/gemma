#[cfg(target_os = "linux")]
mod cases;
#[cfg(target_os = "linux")]
mod editor;
#[cfg(target_os = "linux")]
mod projects;
#[cfg(target_os = "linux")]
mod run;
#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
mod table;

fn main() {
    #[cfg(target_os = "linux")]
    std::process::exit(run::command(std::env::args().skip(1)));
    #[cfg(not(target_os = "linux"))]
    eprintln!("This needs Linux.");
}
