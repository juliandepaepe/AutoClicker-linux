#include "Diag.h"

#include "backend/PortalCommon.h"

#include <QFile>
#include <QSysInfo>

namespace Diag {
QString startupLine(const QString& clickBackend, const QString& hotkeyBackend)
{
    QString distro = QSysInfo::prettyProductName();
    QFile f(QStringLiteral("/etc/os-release"));
    if (f.open(QIODevice::ReadOnly)) {
        for (const QByteArray& l : f.readAll().split('\n'))
            if (l.startsWith("PRETTY_NAME=")) distro = QString::fromUtf8(l.mid(12)).remove('"');
    }
    const QString session = qEnvironmentVariable("XDG_SESSION_TYPE", "unknown");
    QString portals = QStringLiteral("n/a");
    if (session == "wayland")
        portals = QStringLiteral("RemoteDesktop v%1, GlobalShortcuts v%2")
                      .arg(Portal::version("org.freedesktop.portal.RemoteDesktop"))
                      .arg(Portal::version("org.freedesktop.portal.GlobalShortcuts"));
    return QStringLiteral("OS %1, kernel %2, session %3, desktop %4, portals: %5, click backend: %6, hotkey backend: %7")
        .arg(distro, QSysInfo::kernelVersion(), session, qEnvironmentVariable("XDG_CURRENT_DESKTOP", "unknown"),
             portals, clickBackend, hotkeyBackend);
}
}
