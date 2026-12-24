#include "backend/XTestInput.h"

#include <X11/Xlib.h>
#include <X11/extensions/XTest.h>

namespace {
struct ThreadDisplay {
    Display* d = nullptr;
    ~ThreadDisplay() { if (d) XCloseDisplay(d); }
};
thread_local ThreadDisplay t_dpy;
constexpr unsigned kButtons[3] = {1, 3, 2};  // Left, Right, Middle

Display* display()
{
    if (!t_dpy.d) t_dpy.d = XOpenDisplay(nullptr);
    return t_dpy.d;
}

bool send(int btn, bool press)
{
    if (btn < 0 || btn > 2) return false;
    Display* d = display();
    if (!d) return false;
    if (!XTestFakeButtonEvent(d, kButtons[btn], press ? True : False, CurrentTime)) return false;
    XFlush(d);
    return true;
}
}

bool XTestInput::init(QString& err)
{
    Display* d = XOpenDisplay(nullptr);
    if (!d) { err = QStringLiteral("Cannot open X display"); return false; }
    int ev, er, maj, min;
    const bool ok = XTestQueryExtension(d, &ev, &er, &maj, &min);
    XCloseDisplay(d);
    if (!ok) err = QStringLiteral("XTest extension not available");
    return ok;
}

bool XTestInput::down(int btn) { return send(btn, true); }
bool XTestInput::up(int btn) { return send(btn, false); }
