#include "Diag.h"
#include "Log.h"
#include "MainWindow.h"
#include "Settings.h"
#include "backend/PortalCommon.h"
#include "backend/PortalHotkey.h"
#include "backend/PortalInput.h"
#include "backend/X11Hotkey.h"
#include "backend/XTestInput.h"

#include <QApplication>
#include <QDir>
#include <memory>

static const char* kAppId = "io.autoclicker.AutoClicker";

int main(int argc, char** argv)
{
    QApplication app(argc, argv);
    QApplication::setApplicationName(QStringLiteral("AutoClicker"));
    QApplication::setDesktopFileName(QString::fromLatin1(kAppId));

    QString state = qEnvironmentVariable("XDG_STATE_HOME");
    if (state.isEmpty()) state = QDir::homePath() + "/.local/state";
    Log::init(state + "/AutoClicker/AutoClicker.log");
    Log::info(QStringLiteral("==== AutoClicker started ===="));

    const bool wayland = qEnvironmentVariable("XDG_SESSION_TYPE") == "wayland";
    if (wayland) {
        // Unsandboxed apps must register their app ID before any other portal call.
        QString err;
        if (Portal::registerApp(QString::fromLatin1(kAppId), err)) Log::info(QStringLiteral("Portal app ID registered"));
        else Log::warn(QStringLiteral("Portal app ID registration failed: %1").arg(err));
    }

    Settings settings;
    settings.load();

    std::unique_ptr<InputBackend> input;
    std::unique_ptr<HotkeyBackend> hotkey;
    if (wayland) {
        input = std::make_unique<PortalInput>(&settings);
        hotkey = std::make_unique<PortalHotkey>();
    } else {
        input = std::make_unique<XTestInput>();
        hotkey = std::make_unique<X11Hotkey>();
    }
    Log::info(Diag::startupLine(input->name(), hotkey->name()));

    int rc;
    {
        MainWindow w(settings, input.get(), hotkey.get());
        w.show();
        rc = app.exec();
    }
    hotkey.reset();
    input.reset();
    Log::info(QStringLiteral("==== AutoClicker closed ===="));
    return rc;
}
