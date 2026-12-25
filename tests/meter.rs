use std::{
    cell::Cell,
    collections::BTreeSet,
    ffi::{CStr, c_char, c_int, c_void},
    fs::File,
    io::{self, Read},
    os::fd::FromRawFd,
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
    over: Vec<String>,
}

static LEDGER: Mutex<Ledger> = Mutex::new(Ledger {
    tests: 0,
    programs: 0,
    instructions: 0,
    counted: true,
    over: vec![],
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

fn check(over: &mut Vec<String>, used: u64, limit: u64, tell: impl Fn(u64) -> String) {
    if used > limit {
        over.push(tell(used - limit));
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
    check(over, programs, PROGRAMS, |more| {
        format!("{name} starts {programs} programs, {more} more than the {PROGRAMS} of a test.")
    });
    check(over, pause, PAUSE, |more| {
        format!("{name} pauses for {pause} ms, {more} more than the {PAUSE} of a test.")
    });
    let nodes = test.nodes.lock().unwrap_or_else(PoisonError::into_inner);
    if nodes.len() > 1 {
        let nodes = Vec::from_iter(nodes.iter().map(String::as_str)).join(", ");
        over.push(format!(
            "{name} loads the nodes {nodes}. A test loads one node of the libraries, and writes the others itself."
        ));
    }
    let instructions = match used {
        Ok(used) => used,
        Err(error) => {
            if std::mem::take(&mut ledger.counted) {
                eprintln!("The instructions of tests are not counted here: {error}");
            }
            0
        }
    };
    check(&mut ledger.over, instructions, INSTRUCTIONS, |more| {
        let [used, more, limit] = [instructions, more, INSTRUCTIONS].map(millions);
        format!("{name} runs {used} million instructions, {more} more than the {limit} of a test.")
    });
    ledger.tests += 1;
    ledger.programs += programs;
    ledger.instructions += instructions;
    if std::env::var_os("GEMMA_COSTS").is_some() {
        eprintln!("cost {instructions} {pause} {programs} {name}");
    }
    static END: Once = Once::new();
    END.call_once(|| unsafe {
        libc::atexit(end);
    });
}

extern "C" fn end() {
    let mut ledger = ledger();
    let Ledger {
        tests,
        programs,
        instructions,
        ..
    } = *ledger;
    let over = &mut ledger.over;
    if tests >= MANY {
        let limit = PROGRAMS_EACH * tests;
        check(over, programs, limit, |more| {
            format!(
                "These {tests} tests start {programs} programs, {more} more than {PROGRAMS_EACH} for each."
            )
        });
        let limit = INSTRUCTIONS_EACH * tests;
        check(over, instructions, limit, |more| {
            let [used, more, each] = [instructions, more, INSTRUCTIONS_EACH].map(millions);
            format!(
                "These {tests} tests run {used} million instructions, {more} more than {each} for each."
            )
        });
    }
    let own = std::env::current_exe().and_then(|path| path.metadata());
    let size = own.map_or(0, |own| own.len());
    check(over, size, PROGRAM_SIZE, |more| {
        let [size, more, limit] = [size, more, PROGRAM_SIZE].map(millions);
        format!(
            "This test program takes {size} MB, {more} more than the {limit} of a test program."
        )
    });
    if !over.is_empty() {
        eprintln!("\nTests that do too much:\n  {}\n", over.join("\n  "));
        unsafe { libc::_exit(101) };
    }
}

#[allow(dead_code)]
pub fn instructions(work: impl FnOnce()) -> Option<u64> {
    let counter = Counter::start().ok()?;
    work();
    counter.read().ok()
}
