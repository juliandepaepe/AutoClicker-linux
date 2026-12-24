#pragma once
#include "backend/HotkeyBackend.h"

struct _XDisplay;
class QSocketNotifier;

// X11 sessions only: XGrabKey on the root window.
class X11Hotkey : public HotkeyBackend {
    Q_OBJECT
public:
    using HotkeyBackend::HotkeyBackend;
    ~X11Hotkey() override;
    bool bind(int fkeyIndex, QString& err) override;
    QString name() const override { return QStringLiteral("XGrabKey"); }
private:
    void ungrab();
    void onEvents();
    _XDisplay* dpy_ = nullptr;
    QSocketNotifier* notifier_ = nullptr;
    unsigned keycode_ = 0;
};
