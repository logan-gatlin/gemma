#[cfg(target_os = "linux")]
mod beam;
#[cfg(target_os = "linux")]
mod desk;
#[cfg(target_os = "linux")]
mod eye;
#[cfg(target_os = "linux")]
mod shape;
#[cfg(target_os = "linux")]
mod share;

#[cfg(target_os = "linux")]
fn main() {
    let words: Vec<_> = std::env::args().skip(1).collect();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let told = match words[..] {
        ["cameras"] => desk::cameras().map(|names| serde_json::json!(names).to_string()),
        ["ask", project, address, position] => {
            let source = share::Source {
                project: project.to_owned(),
                address: address.to_owned(),
            };
            share::ask(&source, serde_json::from_str(position).unwrap_or_default())
        }
        [ring] => return desk::serve(ring.as_ref()),
        _ => return,
    };
    match told {
        Ok(told) => println!("{told}"),
        Err(trouble) => {
            eprintln!("{trouble}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
