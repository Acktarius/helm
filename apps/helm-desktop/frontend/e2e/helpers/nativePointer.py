"""Real XTest input, restricted to the exact fixture process's GTK window."""
import ctypes as C
import json
import subprocess
import sys
import time

args = json.loads(sys.argv[1])
window = None
for line in subprocess.check_output(["xwininfo", "-root", "-tree"], text=True).splitlines():
    if '"Helm"' not in line:
        continue
    candidate = line.strip().split()[0]
    owner = subprocess.check_output(["xprop", "-id", candidate, "_NET_WM_PID"], text=True)
    if owner.strip().endswith("= " + str(args["pid"])):
        window = int(candidate, 16)
        break
if window is None:
    raise RuntimeError("The exact fixture window is unavailable")
x = C.CDLL("libX11.so.6")
xt = C.CDLL("libXtst.so.6")
x.XOpenDisplay.argtypes = [C.c_char_p]
x.XOpenDisplay.restype = C.c_void_p
d = x.XOpenDisplay(None)
if not d:
    raise RuntimeError("The X11 display is unavailable")
x.XDefaultRootWindow.argtypes = [C.c_void_p]
x.XDefaultRootWindow.restype = C.c_ulong
x.XFlush.argtypes = [C.c_void_p]
x.XCloseDisplay.argtypes = [C.c_void_p]
x.XRaiseWindow.argtypes = [C.c_void_p, C.c_ulong]
x.XSetInputFocus.argtypes = [C.c_void_p, C.c_ulong, C.c_int, C.c_ulong]
x.XTranslateCoordinates.argtypes = [C.c_void_p, C.c_ulong, C.c_ulong, C.c_int, C.c_int, C.POINTER(C.c_int), C.POINTER(C.c_int), C.POINTER(C.c_ulong)]
ox, oy, child = C.c_int(), C.c_int(), C.c_ulong()
x.XTranslateCoordinates(d, window, x.XDefaultRootWindow(d), 0, 0, C.byref(ox), C.byref(oy), C.byref(child))
xt.XTestFakeMotionEvent.argtypes = [C.c_void_p, C.c_int, C.c_int, C.c_int, C.c_ulong]
xt.XTestFakeButtonEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
xt.XTestFakeKeyEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
x.XStringToKeysym.argtypes = [C.c_char_p]
x.XStringToKeysym.restype = C.c_ulong
x.XKeysymToKeycode.argtypes = [C.c_void_p, C.c_ulong]
x.XKeysymToKeycode.restype = C.c_uint

def key(name, down):
    xt.XTestFakeKeyEvent(d, x.XKeysymToKeycode(d, x.XStringToKeysym(name.encode())), down, 0)

def modifiers():
    key("Shift_L", args.get("shiftKey", False))
    key("Control_L", args.get("ctrlKey", False))

def move(point):
    scale = args.get("scale", 1)
    xt.XTestFakeMotionEvent(d, -1, round(ox.value + point[0] * scale), round(oy.value + point[1] * scale), 0)
    x.XFlush(d)

phase = args["phase"]
button = int(args.get("button", 1))
keep_down = False
skip_extra_up = False
try:
    if phase == "begin":
        x.XRaiseWindow(d, window)
        x.XSetInputFocus(d, window, 1, 0)
        modifiers()
        move(args["source"])
        time.sleep(.1)
        xt.XTestFakeButtonEvent(d, 1, True, 0)
        x.XFlush(d)
        time.sleep(.1)
        a, b = args["source"], args["target"]
        for step in range(1, 36):
            move([a[0] + (b[0] - a[0]) * step / 35, a[1] + (b[1] - a[1]) * step / 35])
            time.sleep(.025)
        keep_down = True
    elif phase == "over":
        modifiers()
        move([args["target"][0] + 1, args["target"][1]])
        move(args["target"])
        time.sleep(.1)
        keep_down = True
    elif phase == "drop":
        modifiers()
        move(args["target"])
        time.sleep(.1)
    elif phase == "click":
        x.XRaiseWindow(d, window)
        x.XSetInputFocus(d, window, 1, 0)
        modifiers()
        move(args["target"])
        time.sleep(.1)
        xt.XTestFakeButtonEvent(d, button, True, 0)
        x.XFlush(d)
        time.sleep(.05)
    elif phase == "dblclick":
        # Two complete button cycles inside GTK/GDK double-click time
        # (typically 250–400ms). Playwright locator.dblclick is not a substitute.
        x.XRaiseWindow(d, window)
        x.XSetInputFocus(d, window, 1, 0)
        modifiers()
        move(args["target"])
        time.sleep(.15)
        for index in range(2):
            xt.XTestFakeButtonEvent(d, button, True, 0)
            x.XFlush(d)
            time.sleep(.05)
            xt.XTestFakeButtonEvent(d, button, False, 0)
            x.XFlush(d)
            if index == 0:
                time.sleep(.1)
        skip_extra_up = True
    elif phase == "key":
        x.XRaiseWindow(d, window)
        x.XSetInputFocus(d, window, 1, 0)
        modifiers()
        time.sleep(.05)
        for name in args.get("keys") or [args["key"]]:
            key(name, True)
            x.XFlush(d)
            time.sleep(.05)
            key(name, False)
            x.XFlush(d)
            time.sleep(.05)
    else:
        key("Escape", True)
        key("Escape", False)
finally:
    if not keep_down:
        if not skip_extra_up:
            xt.XTestFakeButtonEvent(d, button if phase in ("click", "dblclick") else 1, False, 0)
            x.XFlush(d)
        time.sleep(.25)
        key("Shift_L", False)
        key("Control_L", False)
    x.XFlush(d)
    x.XCloseDisplay(d)
