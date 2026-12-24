#include "backend/X11Hotkey.h"

#include <QSocketNotifier>

#include <X11/Xlib.h>
#include <X11/keysym.h>

namespace {
int g_xerror = 0;
int onXError(Display*, XErrorEvent* e)
{
    g_xerror = e->error_code;
    return 0;
}
const unsigned kMods[4] = {0, Mod2Mask, LockMask, Mod2Mask | LockMask};  // plain, NumLock, CapsLock, both
}

X11Hotkey::~X11Hotkey()
{
    ungrab();
    if (dpy_) XCloseDisplay(dpy_);
}

void X11Hotkey::ungrab()
{
    if (!dpy_ || !keycode_) return;
    const Window root = DefaultRootWindow(dpy_);
    for (unsigned m : kMods) XUngrabKey(dpy_, int(keycode_), m, root);
    XFlush(dpy_);
    keycode_ = 0;
}

bool X11Hotkey::bind(int fkeyIndex, QString& err)
{
    if (!dpy_) {
        dpy_ = XOpenDisplay(nullptr);
        if (!dpy_) { err = QStringLiteral("Cannot open X display"); return false; }
        notifier_ = new QSocketNotifier(ConnectionNumber(dpy_), QSocketNotifier::Read, this);
        connect(notifier_, &QSocketNotifier::activated, this, &X11Hotkey::onEvents);
    }
    ungrab();
    const KeyCode kc = XKeysymToKeycode(dpy_, XK_F1 + fkeyIndex);
    const Window root = DefaultRootWindow(dpy_);
    g_xerror = 0;
    auto old = XSetErrorHandler(onXError);
    for (unsigned m : kMods) XGrabKey(dpy_, kc, m, root, False, GrabModeAsync, GrabModeAsync);
    XSync(dpy_, False);
    XSetErrorHandler(old);
    keycode_ = kc;
    if (g_xerror == BadAccess) {
        ungrab();
        err = QStringLiteral("Hotkey F%1 is in use by another app").arg(fkeyIndex + 1);
        return false;
    }
    emit bound(QStringLiteral("F%1").arg(fkeyIndex + 1));
    return true;
}

void X11Hotkey::onEvents()
{
    while (XPending(dpy_)) {
        XEvent ev;
        XNextEvent(dpy_, &ev);
        if (ev.type == KeyPress && ev.xkey.keycode == keycode_) emit activated();
    }
}
