use std::{
    cell::Cell,
    collections::BTreeSet,
    ffi::{CStr, c_char, c_int, c_void},
    fs::File,
    io::{self, Read},
    os::fd::FromRawFd,
    process::Command,
    ptr,
    sync::{
        Mutex, MutexGuard, Once, PoisonError,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

const PROGRAMS: u64 = 24;
const INSTRUCTIONS: u64 = 20_000_000_000;
const PAUSE: u64 = 600;
const MANY: u64 = 100;
const PROGRAMS_EACH: u64 = 3;
const INSTRUCTIONS_EACH: u64 = 1_000_000_000;
const PROGRAM_SIZE: u64 = 300_000_000;
const BLAME: &str = "---- ";
const COSTS: &str = "GEMMA_COSTS";
const AGAIN: &str = "GEMMA_COSTS_AGAIN";

#[derive(Default)]
struct Test {
    programs: AtomicU64,
    pause: AtomicU64,
    nodes: Mutex<BTreeSet<String>>,
}

struct Ledger {
    tests: u64,
    programs: u64,
    instructions: u64,
    counted: bool,
    costly: Vec<(String, u64)>,
    over: String,
}

static LEDGER: Mutex<Ledger> = Mutex::new(Ledger {
    tests: 0,
    programs: 0,
    instructions: 0,
    counted: true,
    costly: Vec::new(),
    over: String::new(),
});

thread_local! {
    static TEST: Cell<*const Test> = const { Cell::new(ptr::null()) };
}

type Start = extern "C" fn(*mut c_void) -> *mut c_void;
type Thread = (Start, *mut c_void, *const Test);

fn ledger() -> MutexGuard<'static, Ledger> {
    LEDGER.lock().unwrap_or_else(PoisonError::into_inner)
}

fn current() -> Option<&'static Test> {
    unsafe { TEST.get().as_ref() }
}

#[allow(dead_code)]
pub fn pause(ms: u64) {
    if let Some(test) = current() {
        test.pause.fetch_add(ms, Relaxed);
    }
}

#[allow(dead_code)]
pub fn node(kind: &str) {
    if let Some(test) = current() {
        test.nodes.lock().unwrap().insert(kind.into());
    }
}

fn next<T>(name: &CStr) -> T {
    unsafe {
        let real = libc::dlsym(libc::RTLD_NEXT, name.as_ptr());
        assert!(!real.is_null());
        std::mem::transmute_copy(&real)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_create(
    thread: *mut libc::pthread_t,
    options: *const libc::pthread_attr_t,
    start: Start,
    data: *mut c_void,
) -> c_int {
    type Create = unsafe extern "C" fn(
        *mut libc::pthread_t,
        *const libc::pthread_attr_t,
        Start,
        *mut c_void,
    ) -> c_int;
    let main = unsafe { libc::gettid() == libc::getpid() };
    let test = if main {
        Box::leak(Box::default())
    } else {
        TEST.get()
    };
    let first = if main { measure } else { belong };
    let thread_data: *mut Thread = Box::into_raw(Box::new((start, data, test)));
    unsafe { next::<Create>(c"pthread_create")(thread, options, first, thread_data.cast()) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn posix_spawnp(
    pid: *mut libc::pid_t,
    program: *const c_char,
    files: *const libc::posix_spawn_file_actions_t,
    options: *const libc::posix_spawnattr_t,
    args: *const *mut c_char,
    env: *const *mut c_char,
) -> c_int {
    type Spawn = unsafe extern "C" fn(
        *mut libc::pid_t,
        *const c_char,
        *const libc::posix_spawn_file_actions_t,
        *const libc::posix_spawnattr_t,
        *const *mut c_char,
        *const *mut c_char,
    ) -> c_int;
    if let Some(test) = current() {
        test.programs.fetch_add(1, Relaxed);
    }
    unsafe { next::<Spawn>(c"posix_spawnp")(pid, program, files, options, args, env) }
}

extern "C" fn belong(data: *mut c_void) -> *mut c_void {
    let (start, data, test) = *unsafe { Box::from_raw(data.cast::<Thread>()) };
    TEST.set(test);
    start(data)
}

extern "C" fn measure(data: *mut c_void) -> *mut c_void {
    let (_, _, test) = unsafe { *data.cast::<Thread>() };
    let counter = Counter::start();
    let result = belong(data);
    judge(unsafe { &*test }, counter.and_then(Counter::read));
    result
}

struct Counter(File);

impl Counter {
    fn start() -> io::Result<Self> {
        const HARDWARE: u64 = 0;
        const SIZE: u64 = 64;
        const RETIRED: u64 = 1;
        const INHERIT: u64 = 1 << 1;
        const USER_ONLY: u64 = 1 << 5 | 1 << 6;
        let options = [
            HARDWARE | SIZE << 32,
            RETIRED,
            0,
            0,
            0,
            INHERIT | USER_ONLY,
            0,
            0,
        ];
        let file = unsafe {
            let options = options.as_ptr();
            libc::syscall(libc::SYS_perf_event_open, options, 0, -1, -1, 8)
        };
        if file < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(unsafe { File::from_raw_fd(file as c_int) }))
    }

    fn read(mut self) -> io::Result<u64> {
        let mut bytes = [0; 8];
        self.0.read_exact(&mut bytes)?;
        Ok(u64::from_ne_bytes(bytes))
    }
}

fn check(over: &mut String, name: &str, used: u64, limit: u64, tell: impl Fn() -> String) {
    if used > limit {
        *over += &format!("{BLAME}{name}: too much ----\n{}\n\n", tell());
    }
}

fn millions(instructions: u64) -> u64 {
    instructions.div_ceil(1_000_000)
}

fn judge(test: &Test, used: io::Result<u64>) {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("A test");
    let [programs, pause] = [&test.programs, &test.pause].map(|count| count.load(Relaxed));
    let mut ledger = ledger();
    let Ledger { over, .. } = &mut *ledger;
    check(over, name, programs, PROGRAMS, || {
        format!("It starts {programs} programs. The limit for a test is {PROGRAMS}.")
    });
    check(over, name, pause, PAUSE, || {
        format!("It pauses for {pause} ms. The limit for a test is {PAUSE} ms.")
    });
    let nodes = test.nodes.lock().unwrap_or_else(PoisonError::into_inner);
    check(over, name, nodes.len() as u64, 1, || {
        let nodes = Vec::from_iter(nodes.iter().map(String::as_str)).join(", ");
        format!(
            "It loads the nodes {nodes}. The limit for a test is one node of the libraries. It writes the others itself."
        )
    });
    let instructions = match used {
        Ok(used) => used,
        Err(error) => {
            if std::mem::take(&mut ledger.counted) {
                eprintln!("The instructions of tests are not counted here: {error}");
            }
            0
        }
    };
    if instructions > INSTRUCTIONS {
        ledger.costly.push((name.into(), instructions));
    }
    ledger.tests += 1;
    ledger.programs += programs;
    ledger.instructions += instructions;
    if std::env::var_os(COSTS).is_some() {
        eprintln!("cost {instructions} {pause} {programs} {name}");
    }
    static END: Once = Once::new();
    END.call_once(|| unsafe {
        libc::atexit(end);
    });
}

fn again(name: Option<&str>, tests: u64) -> Option<u64> {
    let own = std::env::current_exe().ok()?;
    let mut run = Command::new(own);
    if let Some(name) = name {
        run.args([name, "--exact"]);
    }
    let result = run.env_remove(COSTS).env(AGAIN, "1").output().ok()?;
    if !result.status.success() {
        return None;
    }
    let total = format!("total {tests} ");
    String::from_utf8_lossy(&result.stderr)
        .lines()
        .find_map(|line| line.strip_prefix(&total)?.parse().ok())
}

extern "C" fn end() {
    let mut ledger = ledger();
    if std::env::var_os(AGAIN).is_some() {
        if ledger.counted {
            eprintln!("total {} {}", ledger.tests, ledger.instructions);
        }
        return;
    }
    for (name, first) in std::mem::take(&mut ledger.costly) {
        let runs = (0..2).filter_map(|_| again(Some(&name), 1));
        let used = runs.min().unwrap_or(first);
        check(&mut ledger.over, &name, used, INSTRUCTIONS, || {
            let [used, limit] = [used, INSTRUCTIONS].map(millions);
            format!("It runs {used} million instructions. The limit for a test is {limit} million.")
        });
    }
    let Ledger {
        tests,
        programs,
        instructions,
        ..
    } = *ledger;
    let over = &mut ledger.over;
    let whole = std::env::args_os().len() == 1;
    if whole && tests >= MANY {
        let name = format!("all {tests} tests");
        check(over, &name, programs, PROGRAMS_EACH * tests, || {
            let limit = PROGRAMS_EACH * tests;
            format!(
                "They start {programs} programs. The limit is {PROGRAMS_EACH} for each, {limit} together."
            )
        });
        let limit = INSTRUCTIONS_EACH * tests;
        let instructions = if instructions > limit {
            again(None, tests).unwrap_or(instructions)
        } else {
            instructions
        };
        check(over, &name, instructions, limit, || {
            let [used, each, limit] = [instructions, INSTRUCTIONS_EACH, limit].map(millions);
            format!(
                "They run {used} million instructions. The limit is {each} million for each, {limit} million together."
            )
        });
    }
    let own = std::env::current_exe().and_then(|path| path.metadata());
    let size = own.map_or(0, |own| own.len());
    check(over, "the test program", size, PROGRAM_SIZE, || {
        let [size, limit] = [size, PROGRAM_SIZE].map(millions);
        format!("It takes {size} MB. The limit is {limit} MB.")
    });
    let all = in_this_run(over);
    if !all.is_empty() {
        let count = all.matches(BLAME).count();
        eprintln!("\nfailures:\n\n{all}test result: FAILED. {count} too much\n");
    }
    if !over.is_empty() {
        unsafe { libc::_exit(101) };
    }
}

fn in_this_run(over: &str) -> String {
    let parent = unsafe { libc::getppid() };
    let about = std::fs::read_to_string(format!("/proc/{parent}/stat")).unwrap_or_default();
    let born = about.split_whitespace().rev().nth(30).unwrap_or_default();
    let file = std::env::temp_dir().join(format!("gemma-tests-{parent}-{born}"));
    let all = std::fs::read_to_string(&file).unwrap_or_default() + over;
    if !over.is_empty() {
        let _ = std::fs::write(&file, &all);
    }
    all
}

#[allow(dead_code)]
pub fn instructions(work: impl FnOnce()) -> Option<u64> {
    let counter = Counter::start().ok()?;
    work();
    counter.read().ok()
}
