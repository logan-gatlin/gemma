#[cfg(windows)]
use std::os::windows::{
    ffi::OsStrExt as _,
    fs::{FileExt as _, symlink_file},
    process::CommandExt as _,
};
#[cfg(unix)]
use std::os::{
    fd::AsRawFd as _,
    unix::{
        fs::{FileExt as _, PermissionsExt as _, symlink},
        process::CommandExt as _,
    },
};
use std::{
    env,
    fs::{self, File, Metadata},
    io,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};
use tempfile::{NamedTempFile, PersistError};

pub fn own() -> io::Result<PathBuf> {
    if cfg!(target_os = "linux") {
        Ok("/proc/self/exe".into())
    } else {
        env::current_exe()
    }
}

pub fn pass_on(file: File) {
    #[cfg(unix)]
    unsafe {
        libc::fcntl(file.as_raw_fd(), libc::F_SETFD, 0);
    }
    std::mem::forget(file);
}

pub fn become_program(program: &mut Command) -> io::Error {
    #[cfg(unix)]
    return program.exec();
    #[cfg(windows)]
    match program.status() {
        Ok(end) => std::process::exit(end.code().unwrap_or(1)),
        Err(error) => error,
    }
}

pub fn unseen(program: &mut Command) -> &mut Command {
    #[cfg(windows)]
    program.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    program
}

pub fn group_apart(program: &mut Command) -> &mut Command {
    #[cfg(unix)]
    program.process_group(0);
    program
}

pub fn pixels_per_step(scale: f64) -> f64 {
    if cfg!(target_os = "macos") { scale } else { 1. }
}

pub fn spare_disk() {
    #[cfg(target_os = "linux")]
    unsafe {
        const PROCESS: i32 = 1;
        const IDLE: i32 = 3 << 13;
        libc::syscall(libc::SYS_ioprio_set, PROCESS, 0, IDLE);
    }
}

pub fn step_back(by: i32) {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::nice(by);
    }
    #[cfg(target_os = "macos")]
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, -by.min(15));
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
        SetThreadPriority(GetCurrentThread(), -(by / 8 + 1).min(2));
    }
}

pub fn link(target: impl AsRef<Path>, at: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(unix)]
    return symlink(target, at);
    #[cfg(windows)]
    {
        let (target, at) = (target.as_ref(), at.as_ref());
        if at.parent().unwrap_or(at).join(target).is_dir() {
            link_folder(target, at)
        } else {
            symlink_file(target.components().collect::<PathBuf>(), at)
        }
    }
}

pub fn link_folder(target: impl AsRef<Path>, at: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(unix)]
    return symlink(target, at);
    #[cfg(windows)]
    {
        let at = at.as_ref();
        junction::create(at.parent().unwrap_or(at).join(target), at)
    }
}

fn held(error: &io::Error, tries: &mut u32) -> bool {
    *tries += 1;
    let held = cfg!(windows) && *tries < 20 && matches!(error.raw_os_error(), Some(5 | 32));
    if held {
        thread::sleep(Duration::from_millis(50));
    }
    held
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(error) if held(&error, &mut tries) => {}
            done => return done,
        }
    }
}

pub fn persist(mut file: NamedTempFile, to: &Path) -> Result<File, PersistError> {
    let mut tries = 0;
    loop {
        match file.persist(to) {
            Err(failure) if held(&failure.error, &mut tries) => file = failure.file,
            done => return done,
        }
    }
}

pub fn unlink_folder(at: &Path) -> io::Result<()> {
    if cfg!(windows) {
        fs::remove_dir(at)
    } else {
        fs::remove_file(at)
    }
}

pub fn runs(file: &Metadata) -> bool {
    #[cfg(unix)]
    return file.permissions().mode() & 0o100 != 0;
    #[cfg(windows)]
    {
        let _ = file;
        false
    }
}

pub fn let_run(file: &File) -> io::Result<()> {
    #[cfg(unix)]
    {
        let mut rights = file.metadata()?.permissions();
        rights.set_mode(rights.mode() | (rights.mode() & 0o444) >> 2);
        file.set_permissions(rights)?;
    }
    #[cfg(windows)]
    let _ = file;
    Ok(())
}

pub fn begin_with(options: &mut tempfile::Builder, mode: u32) {
    #[cfg(unix)]
    options.permissions(fs::Permissions::from_mode(mode));
    #[cfg(windows)]
    let _ = (options, mode);
}

pub fn let_write(path: &Path) -> io::Result<()> {
    let before = fs::metadata(path)?.permissions();
    let mut rights = before.clone();
    #[cfg(unix)]
    rights.set_mode(rights.mode() | 0o200);
    #[cfg(windows)]
    #[allow(clippy::permissions_set_readonly_false)]
    rights.set_readonly(false);
    if rights != before {
        fs::set_permissions(path, rights)?;
    }
    Ok(())
}

pub fn read_at(file: &File, into: &mut [u8], at: u64) -> io::Result<()> {
    #[cfg(unix)]
    return file.read_exact_at(into, at);
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < into.len() {
            match file.seek_read(&mut into[done..], at + done as u64)? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                more => done += more,
            }
        }
        Ok(())
    }
}

pub fn write_at(file: &File, bytes: &[u8], at: u64) -> io::Result<()> {
    #[cfg(unix)]
    return file.write_all_at(bytes, at);
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < bytes.len() {
            done += file.seek_write(&bytes[done..], at + done as u64)?;
        }
        Ok(())
    }
}

pub fn room(folder: &Path) -> Option<u64> {
    #[cfg(unix)]
    unsafe {
        let name = std::ffi::CString::new(folder.as_os_str().as_encoded_bytes()).ok()?;
        let mut room = std::mem::zeroed::<libc::statvfs>();
        let done = libc::statvfs(name.as_ptr(), &raw mut room) == 0;
        #[allow(clippy::unnecessary_cast)]
        done.then_some(room.f_bavail as u64 * room.f_frsize as u64)
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let mut room = 0;
        let none = std::ptr::null_mut();
        let done = GetDiskFreeSpaceExW(wide(folder).as_ptr(), &raw mut room, none, none);
        (done != 0).then_some(room)
    }
}

#[cfg(windows)]
pub fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

pub fn write_down(folder: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let folder = File::open(folder)?;
        if unsafe { libc::syncfs(folder.as_raw_fd()) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(not(target_os = "linux"))]
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let (path, kind) = (entry.path(), entry.file_type()?);
        if kind.is_dir() {
            write_down(&path)?;
        } else if kind.is_file() {
            File::options().append(true).open(path)?.sync_all()?;
        }
    }
    Ok(())
}
