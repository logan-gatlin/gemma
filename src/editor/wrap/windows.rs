use super::hold::{Grasp, Line, REST};
use std::{
    cell::Cell,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::{
            Input::{
                GetRawInputData,
                KeyboardAndMouse::{GetAsyncKeyState, GetCapture, VK_LBUTTON, VK_RBUTTON},
                MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
                RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEMOUSE, RegisterRawInputDevices,
            },
            WindowsAndMessaging::{
                CallNextHookEx, CreateWindowExW, DestroyWindow, DispatchMessageW, GUITHREADINFO,
                GetCursorPos, GetGUIThreadInfo, GetSystemMetrics, HC_ACTION, HHOOK, HWND_MESSAGE,
                MSG, MSLLHOOKSTRUCT, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
                PeekMessageW, QS_ALLINPUT, SM_REMOTESESSION, SM_SWAPBUTTON, SetWindowsHookExW,
                UnhookWindowsHookEx, WH_MOUSE_LL, WM_INPUT, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_RBUTTONUP,
            },
        },
    },
    w,
};

const PEN: usize = 0xff515700;
const DESKTOP: u16 = 1;
const MOUSE: u16 = 2;

thread_local! {
    static WAY: Cell<[i32; 2]> = const { Cell::new([0; 2]) };
    static OVER: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn told(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let pass = || unsafe { CallNextHookEx(Default::default(), code, what, about) };
    if code != HC_ACTION as i32 || OVER.get() {
        return pass();
    }
    let about = unsafe { &*(about as *const MSLLHOOKSTRUCT) };
    let let_go = [WM_LBUTTONUP, WM_RBUTTONUP].contains(&(what as u32));
    if let_go || about.dwExtraInfo & 0xffffff00 == PEN {
        OVER.set(true);
        return pass();
    }
    let Some(from) = pointer().filter(|_| what as u32 == WM_MOUSEMOVE) else {
        return pass();
    };
    let [x, y] = WAY.get();
    WAY.set([x + about.pt.x - from[0], y + about.pt.y - from[1]]);
    1
}

fn pointer() -> Option<[i32; 2]> {
    let mut at = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut at) } != 0).then_some([at.x, at.y])
}

fn listen(flags: u32, window: HWND) -> bool {
    let mouse = RAWINPUTDEVICE {
        usUsagePage: DESKTOP,
        usUsage: MOUSE,
        dwFlags: flags,
        hwndTarget: window,
    };
    unsafe { RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}

fn places(input: LPARAM) -> bool {
    let mut raw = unsafe { zeroed::<RAWINPUT>() };
    let mut size = size_of::<RAWINPUT>() as u32;
    let head = size_of::<RAWINPUTHEADER>() as u32;
    let into = (&raw mut raw).cast();
    let read = unsafe { GetRawInputData(input as _, RID_INPUT, into, &mut size, head) };
    read != u32::MAX
        && raw.header.dwType == RIM_TYPEMOUSE
        && unsafe { raw.data.mouse }.usFlags & MOUSE_MOVE_ABSOLUTE != 0
}

#[derive(Clone, Copy)]
pub(super) struct Press {
    thread: u32,
    window: usize,
    scale: f64,
}

impl Press {
    pub(super) fn new(scale: f32) -> Self {
        Self {
            thread: unsafe { GetCurrentThreadId() },
            window: unsafe { GetCapture() } as usize,
            scale: scale.into(),
        }
    }

    fn lasts(&self) -> bool {
        let mut thread = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..unsafe { zeroed() }
        };
        let known = unsafe { GetGUIThreadInfo(self.thread, &mut thread) } != 0;
        let button = match unsafe { GetSystemMetrics(SM_SWAPBUTTON) } {
            0 => VK_LBUTTON,
            _ => VK_RBUTTON,
        };
        let down = unsafe { GetAsyncKeyState(button.into()) } < 0;
        known && down && thread.hwndCapture as usize == self.window
    }
}

pub(super) struct Hook {
    hook: HHOOK,
    window: HWND,
    pinned: Option<[i32; 2]>,
    press: Press,
}

impl Hook {
    pub(super) fn new(press: Press, line: &Line) -> Option<Self> {
        if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 {
            return None;
        }
        let own = unsafe { GetModuleHandleW(null()) };
        let class = w!("STATIC");
        let top = HWND_MESSAGE;
        let window = unsafe {
            CreateWindowExW(
                0,
                class,
                null(),
                0,
                0,
                0,
                0,
                0,
                top,
                null_mut(),
                own,
                null(),
            )
        };
        listen(RIDEV_INPUTSINK, window);
        let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(told), own, 0) };
        let hook = Self {
            hook,
            window,
            pinned: pointer(),
            press,
        };
        if hook.hook.is_null() || hook.pinned.is_none() {
            return None;
        }
        line.holds();
        Some(hook)
    }
}

impl Grasp for Hook {
    fn tend(&mut self, line: &Line) -> bool {
        let mut placed = false;
        let mut message = unsafe { zeroed::<MSG>() };
        while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            placed |= message.message == WM_INPUT && places(message.lParam);
            unsafe { DispatchMessageW(&message) };
        }
        let way = WAY.take();
        if placed {
            OVER.set(true);
        } else if way != [0; 2] {
            line.moved(way.map(|n| f64::from(n) / self.press.scale));
        }
        !OVER.get() && self.press.lasts() && pointer() == self.pinned
    }

    fn rest(&mut self) {
        let (time, flags) = (REST.as_millis() as u32, MWMO_INPUTAVAILABLE);
        unsafe { MsgWaitForMultipleObjectsEx(0, null(), time, QS_ALLINPUT, flags) };
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe { UnhookWindowsHookEx(self.hook) };
        listen(RIDEV_REMOVE, null_mut());
        unsafe { DestroyWindow(self.window) };
    }
}
