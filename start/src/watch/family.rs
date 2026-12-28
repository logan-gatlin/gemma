use std::{
    io,
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

#[cfg(unix)]
pub fn launch() -> io::Result<()> {
    use std::{
        env,
        os::{fd::IntoRawFd as _, unix::process::CommandExt as _},
        process::{self, Stdio},
        sync::atomic::{AtomicI32, Ordering::Relaxed},
    };

    static LIFETIME: AtomicI32 = AtomicI32::new(-1);
    extern "C" fn close(_: i32) {
        let pipe = LIFETIME.swap(-1, Relaxed);
        if pipe >= 0 {
            unsafe {
                libc::close(pipe);
            }
        }
    }

    if env::args_os()
        .nth(1)
        .is_some_and(|word| word == "--supervise")
    {
        return Ok(());
    }
    let mut child = Command::new(gemma_shared::system::own()?)
        .arg("--supervise")
        .process_group(0)
        .stdin(Stdio::piped())
        .spawn()?;
    LIFETIME.store(child.stdin.take().unwrap().into_raw_fd(), Relaxed);
    for sign in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        unsafe {
            libc::signal(sign, close as extern "C" fn(i32) as usize);
        }
    }
    process::exit(child.wait()?.code().unwrap_or(1))
}

#[cfg(unix)]
pub fn prepare(command: &mut Command) -> io::Result<()> {
    use std::os::unix::process::CommandExt as _;
    unsafe {
        if libc::signal(libc::SIGCHLD, libc::SIG_DFL) == libc::SIG_ERR {
            return Err(io::Error::last_os_error());
        }
        #[cfg(target_os = "linux")]
        if libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) < 0 {
            return Err(io::Error::last_os_error());
        }
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(())
}

#[cfg(unix)]
pub struct Group(libc::pid_t);

#[cfg(unix)]
impl Group {
    pub fn new(player: &Child) -> io::Result<Self> {
        Ok(Self(player.id() as libc::pid_t))
    }

    fn stop(&self) -> io::Result<()> {
        if unsafe { libc::killpg(self.0, libc::SIGKILL) } < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error);
            }
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn empty(&self) -> io::Result<bool> {
        loop {
            match unsafe { libc::waitpid(-self.0, std::ptr::null_mut(), libc::WNOHANG) } {
                0 => return Ok(false),
                -1 => {
                    let error = io::Error::last_os_error();
                    match error.raw_os_error() {
                        Some(libc::ECHILD) => return Ok(true),
                        Some(libc::EINTR) => continue,
                        _ => return Err(error),
                    }
                }
                _ => (),
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn empty(&self) -> io::Result<bool> {
        if unsafe { libc::killpg(self.0, 0) } == 0 {
            return Ok(false);
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(true)
        } else {
            Err(error)
        }
    }
}

#[cfg(windows)]
pub fn prepare(_: &mut Command) -> io::Result<()> {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX, SetErrorMode,
    };
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    }
    Ok(())
}

#[cfg(windows)]
pub struct Group(std::os::windows::io::OwnedHandle);

#[cfg(windows)]
impl Group {
    pub fn new(player: &Child) -> io::Result<Self> {
        use std::{
            os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle},
            ptr::null,
        };
        use windows_sys::Win32::System::JobObjects::*;
        let raw = unsafe { CreateJobObjectW(null(), null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        unsafe {
            if SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            ) == 0
                || AssignProcessToJobObject(raw, player.as_raw_handle()) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self(job))
    }

    fn stop(&self) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle as _;
        use windows_sys::Win32::System::JobObjects::*;
        let job = self.0.as_raw_handle();
        if unsafe { TerminateJobObject(job, 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn empty(&self) -> io::Result<bool> {
        use std::os::windows::io::AsRawHandle as _;
        use windows_sys::Win32::System::JobObjects::*;
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        let read = unsafe {
            QueryInformationJobObject(
                self.0.as_raw_handle(),
                JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                size_of_val(&info) as u32,
                std::ptr::null_mut(),
            )
        };
        if read == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(info.ActiveProcesses == 0)
    }
}

impl Group {
    pub fn finish(self, player: &mut Child, closing: bool) -> io::Result<ExitStatus> {
        let tick = Duration::from_millis(20);
        let until = Instant::now() + Duration::from_secs(if closing { 5 } else { 1 });
        if !closing {
            drop(player.stdin.take());
        }
        loop {
            #[cfg(target_os = "macos")]
            let done = self.empty()?;
            #[cfg(not(target_os = "macos"))]
            let done = player.try_wait()?.is_some();
            if done {
                break;
            }
            if Instant::now() >= until {
                let _ = player.kill();
                #[cfg(not(target_os = "macos"))]
                player.wait()?;
                break;
            }
            thread::sleep(tick);
        }
        let until = Instant::now() + Duration::from_secs(3);
        while !self.empty()? {
            if Instant::now() >= until {
                self.stop()?;
                let status = player.wait()?;
                while !self.empty()? {
                    thread::sleep(tick);
                }
                return Ok(status);
            }
            thread::sleep(tick);
        }
        player.wait()
    }
}
