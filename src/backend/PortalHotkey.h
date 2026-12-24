#pragma once
#include "backend/HotkeyBackend.h"
#include <QDBusArgument>
#include <QDBusObjectPath>
#include <QVariantMap>

struct PortalShortcut {
    QString id;
    QVariantMap options;
};
Q_DECLARE_METATYPE(PortalShortcut)
using PortalShortcutList = QList<PortalShortcut>;
Q_DECLARE_METATYPE(PortalShortcutList)
QDBusArgument& operator<<(QDBusArgument& a, const PortalShortcut& s);
const QDBusArgument& operator>>(const QDBusArgument& a, PortalShortcut& s);

// Global hotkey through org.freedesktop.portal.GlobalShortcuts (Wayland).
class PortalHotkey : public HotkeyBackend {
    Q_OBJECT
public:
    explicit PortalHotkey(QObject* parent = nullptr);
    ~PortalHotkey() override;
    bool bind(int fkeyIndex, QString& err) override;
    QString name() const override { return QStringLiteral("xdg-desktop-portal GlobalShortcuts"); }
private slots:
    void onActivated(const QDBusObjectPath& session, const QString& id, qulonglong timestamp, const QVariantMap& opts);
private:
    void closeSession();
    void bindShortcuts(int fkeyIndex, quint64 generation);
    QString session_;
    quint64 generation_ = 0;
};
