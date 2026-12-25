import ctypes, sys, time

x11, test = ctypes.CDLL("libX11.so.6"), ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
screen = ctypes.c_void_p(x11.XOpenDisplay(sys.argv[1].encode()))
at = [720.0, 450.0]


def put(x, y):
    at[:] = x, y
    test.XTestFakeMotionEvent(screen, -1, round(x), round(y), 0)
    x11.XFlush(screen)


def glide(x, y, seconds):
    if not seconds:
        return put(x, y)
    (a, b), steps, began = at, max(2, int(seconds * 90)), time.perf_counter()
    for step in range(1, steps + 1):
        part = step / steps
        part = part * part * part * (part * (6 * part - 15) + 10)
        put(a + (x - a) * part, b + (y - b) * part)
        time.sleep(max(0, began + seconds * step / steps - time.perf_counter()))


for line in sys.stdin:
    verb, *given = line.split()
    if verb == "to":
        glide(*map(float, given))
    elif verb == "wait":
        time.sleep(float(given[0]))
    else:
        test.XTestFakeButtonEvent(screen, int(given[0]) if given else 1, verb == "down", 0)
        x11.XFlush(screen)
        time.sleep(0.05)
