#[cfg(unix)]
use rustix::{
    fs::{CWD, RenameFlags, renameat_with},
    io::Errno,
};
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
    fs::{self, File},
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

#[cfg(unix)]
pub fn session_apart(program: &mut Command) -> &mut Command {
    let apart = || match unsafe { libc::setsid() } {
        -1 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    };
    unsafe { program.pre_exec(apart) }
}

#[cfg(unix)]
pub fn end_group(leader: &std::process::Child) {
    unsafe { libc::kill(-(leader.id() as i32), libc::SIGKILL) };
}

#[cfg(unix)]
pub fn lead_family() -> io::Result<()> {
    match unsafe { libc::setpgid(0, 0) } {
        -1 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

#[cfg(windows)]
pub fn lead_family() -> io::Result<()> {
    use windows_sys::Win32::System::{JobObjects::*, Threading::GetCurrentProcess};
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let done = unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        !job.is_null()
            && SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            ) != 0
            && AssignProcessToJobObject(job, GetCurrentProcess()) != 0
    };
    done.then_some(()).ok_or_else(io::Error::last_os_error)
}

pub fn end_family() -> ! {
    #[cfg(unix)]
    unsafe {
        if libc::getpgrp() == libc::getpid() {
            libc::kill(0, libc::SIGKILL);
        }
    }
    std::process::exit(0)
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

fn patiently<T>(act: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 0;
    loop {
        match act() {
            Err(error) if held(&error, &mut tries) => {}
            done => return done,
        }
    }
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(windows)]
    lasting(from)?;
    patiently(|| fs::rename(from, to))
}

pub fn remove(file: &Path) -> io::Result<()> {
    patiently(|| fs::remove_file(file))
}

#[cfg(unix)]
pub fn put(from: &Path, to: &Path) -> io::Result<()> {
    if done(renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE))? {
        return Ok(());
    }
    if fs::symlink_metadata(from)?.is_dir() {
        fs::create_dir(to)?;
        return fs::rename(from, to).inspect_err(|_| _ = fs::remove_dir(to));
    }
    let claim = File::create_new(to)?;
    fs::rename(from, to).inspect_err(|_| {
        use std::os::unix::fs::MetadataExt as _;
        if let (Ok(own), Ok(now)) = (claim.metadata(), fs::symlink_metadata(to))
            && now.len() == 0
            && own.ino() == now.ino()
            && own.dev() == now.dev()
        {
            let _ = fs::remove_file(to);
        }
    })
}

#[cfg(windows)]
pub fn put(from: &Path, to: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let (from, to) = (lasting(from)?, long(to)?);
    patiently(|| ended(unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) }))
}

#[cfg(windows)]
fn ended(well: i32) -> io::Result<()> {
    if well == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn long(path: &Path) -> io::Result<Vec<u16>> {
    use std::path::{Component, Prefix};
    let path = std::path::absolute(path)?;
    let (start, skip) = match path.components().next() {
        Some(Component::Prefix(start)) => match start.kind() {
            Prefix::Disk(_) => (r"\\?\", 0),
            Prefix::UNC(..) => (r"\\?\UNC\", 2),
            _ => ("", 0),
        },
        _ => ("", 0),
    };
    let path = path.as_os_str().encode_wide().skip(skip);
    let path: Vec<_> = start.encode_utf16().chain(path).collect();
    if path.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(path.into_iter().chain([0]).collect())
}

#[cfg(windows)]
fn lasting(path: &Path) -> io::Result<Vec<u16>> {
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_TEMPORARY, GetFileAttributesW, INVALID_FILE_ATTRIBUTES, SetFileAttributesW,
    };
    let path = long(path)?;
    unsafe {
        let own = GetFileAttributesW(path.as_ptr());
        if own != INVALID_FILE_ATTRIBUTES && own & FILE_ATTRIBUTE_TEMPORARY != 0 {
            SetFileAttributesW(path.as_ptr(), own & !FILE_ATTRIBUTE_TEMPORARY);
        }
    }
    Ok(path)
}

#[cfg(unix)]
fn done(renamed: Result<(), Errno>) -> io::Result<bool> {
    match renamed {
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => Ok(false),
        renamed => Ok(renamed.map(|()| true)?),
    }
}

#[cfg(unix)]
pub fn exchange(made: &Path, goal: &Path) -> io::Result<Option<PathBuf>> {
    let swapped = done(renameat_with(CWD, made, CWD, goal, RenameFlags::EXCHANGE))?;
    Ok(swapped.then(|| made.to_owned()))
}

#[cfg(windows)]
pub fn exchange(made: &Path, goal: &Path) -> io::Result<Option<PathBuf>> {
    use windows_sys::Win32::Storage::FileSystem::{
        REPLACEFILE_IGNORE_ACL_ERRORS, REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW,
    };
    const UNKNOWN: i32 = 1;
    const UNSUPPORTED: i32 = 50;
    const HALF: i32 = 1177;
    let (new, there) = (lasting(made)?, long(goal)?);
    if fs::symlink_metadata(goal)?.is_symlink() {
        return Ok(None);
    }
    let flags = REPLACEFILE_IGNORE_ACL_ERRORS | REPLACEFILE_IGNORE_MERGE_ERRORS;
    let folder = tempfile::Builder::new()
        .prefix(".gemma-")
        .tempdir_in(goal.parent().unwrap_or(goal))?;
    let old = folder.path().join("original");
    let (back, none) = (long(&old)?, std::ptr::null());
    let folder = folder.keep();
    let swap = || unsafe {
        let (there, new, back) = (there.as_ptr(), new.as_ptr(), back.as_ptr());
        ended(ReplaceFileW(there, new, back, flags, none, none))
    };
    let Err(error) = patiently(swap) else {
        return Ok(Some(old));
    };
    if error.raw_os_error() == Some(HALF) {
        let _ = put(&old, goal);
    }
    if fs::remove_dir(folder).is_err() {
        let (goal, old) = (goal.display(), old.display());
        return Err(io::Error::other(format!(
            "Could not replace {goal}: {error}. Check {old}."
        )));
    }
    match error.raw_os_error() {
        Some(UNKNOWN | UNSUPPORTED) => Ok(None),
        _ => Err(error),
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

pub fn runs(file: &Path) -> bool {
    let Ok(about) = file.metadata() else {
        return false;
    };
    #[cfg(unix)]
    return about.is_file() && about.permissions().mode() & 0o100 != 0;
    #[cfg(windows)]
    {
        let kind = file.extension().map(|kind| kind.to_ascii_lowercase());
        about.is_file()
            && kind.is_some_and(|kind| ["exe", "cmd", "bat", "com"].iter().any(|own| kind == *own))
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
            match file.seek_write(&bytes[done..], at + done as u64)? {
                0 => return Err(io::ErrorKind::WriteZero.into()),
                more => done += more,
            }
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
        let folder = long(folder).ok()?;
        let done = GetDiskFreeSpaceExW(folder.as_ptr(), &raw mut room, none, none);
        (done != 0).then_some(room)
    }
}

#[cfg(windows)]
pub fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

pub fn write_down(folder: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    sync_volume(&File::open(folder)?)?;
    #[cfg(not(target_os = "linux"))]
    settle(folder)?;
    Ok(())
}

#[cfg(target_os = "linux")]
pub(crate) fn sync_volume(file: &File) -> io::Result<()> {
    if unsafe { libc::syncfs(file.as_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn settle(made: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(made)?.file_type();
    if kind.is_dir() {
        return fs::read_dir(made)?.try_for_each(|entry| settle(&entry?.path()));
    }
    if !kind.is_file() {
        return Ok(());
    }
    File::options()
        .read(true)
        .write(cfg!(windows))
        .open(made)?
        .sync_all()
}

#[cfg(target_os = "linux")]
pub fn renumbered(folder: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt as _;
    const FAT: [i64; 2] = [0x4d44, 0x2011_bab0];
    let kind = rustix::fs::statfs(folder).ok()?.f_type;
    FAT.iter().find(|fat| **fat == kind as i64)?;
    let device = fs::metadata(folder).ok()?.dev();
    let inside = |dir: &&Path| fs::metadata(dir).is_ok_and(|dir| dir.dev() == device);
    let top = folder.ancestors().take_while(inside).last()?;
    let volumes = fs::read_dir("/dev/disk/by-uuid").ok()?;
    let volume = volumes.flatten().find(|volume| {
        let real = fs::metadata(volume.path());
        real.is_ok_and(|real| real.rdev() == device)
    })?;
    let (volume, place) = (volume.file_name(), folder.strip_prefix(top).ok()?);
    Some(format!("{} {}", volume.display(), place.display()))
}

#[cfg(not(target_os = "linux"))]
pub fn renumbered(_: &Path) -> Option<String> {
    None
}
