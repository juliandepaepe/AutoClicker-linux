#include "backend/PortalHotkey.h"

#include "Log.h"
#include "backend/PortalCommon.h"

#include <QDBusMessage>
#include <QDBusMetaType>

namespace {
const QString kGS = QStringLiteral("org.freedesktop.portal.GlobalShortcuts");
const QString kUnavailable = QStringLiteral("Global hotkey unavailable - use the button");
}

QDBusArgument& operator<<(QDBusArgument& a, const PortalShortcut& s)
{
    a.beginStructure();
    a << s.id << s.options;
    a.endStructure();
    return a;
}
const QDBusArgument& operator>>(const QDBusArgument& a, PortalShortcut& s)
{
    a.beginStructure();
    a >> s.id >> s.options;
    a.endStructure();
    return a;
}

PortalHotkey::PortalHotkey(QObject* parent) : HotkeyBackend(parent)
{
    qDBusRegisterMetaType<PortalShortcut>();
    qDBusRegisterMetaType<PortalShortcutList>();
    Portal::bus().connect(Portal::service(), Portal::objectPath(), kGS, QStringLiteral("Activated"), this,
                          SLOT(onActivated(QDBusObjectPath,QString,qulonglong,QVariantMap)));
}

PortalHotkey::~PortalHotkey() { closeSession(); }

void PortalHotkey::closeSession()
{
    if (session_.isEmpty()) return;
    QDBusMessage m = QDBusMessage::createMethodCall(Portal::service(), session_,
                                                    QStringLiteral("org.freedesktop.portal.Session"), QStringLiteral("Close"));
    Portal::bus().call(m, QDBus::Block, 2000);
    session_.clear();
}

bool PortalHotkey::bind(int fkeyIndex, QString& err)
{
    if (Portal::version(kGS) == 0) { err = kUnavailable; return false; }
    // A session can only bind once, so rebinding means a fresh session.
    closeSession();
    const quint64 gen = ++generation_;
    auto* rq = new PortalRequest([this, fkeyIndex, gen](uint r, const QVariantMap& res) {
        if (gen != generation_) return;  // superseded by a newer bind()
        if (r != 0) {
            Log::warn(QStringLiteral("GlobalShortcuts CreateSession response %1").arg(r));
            emit failed(kUnavailable);
            return;
        }
        session_ = Portal::sessionFromResults(res);
        bindShortcuts(fkeyIndex, gen);
    });
    rq->setParent(this);
    const QVariantMap opt{{"handle_token", rq->token()}, {"session_handle_token", Portal::newToken()}};
    rq->call(kGS, QStringLiteral("CreateSession"), {opt}, [this](const QString& e) {
        Log::warn(e);
        emit failed(kUnavailable);
    });
    return true;
}

void PortalHotkey::bindShortcuts(int fkeyIndex, quint64 gen)
{
    const QString key = QStringLiteral("F%1").arg(fkeyIndex + 1);
    auto* rq = new PortalRequest([this, key, gen](uint r, const QVariantMap& res) {
        if (gen != generation_) return;
        if (r != 0) {
            Log::warn(QStringLiteral("BindShortcuts response %1").arg(r));
            emit failed(kUnavailable);
            return;
        }
        PortalShortcutList list;
        const QVariant v = res.value(QStringLiteral("shortcuts"));
        if (v.canConvert<QDBusArgument>()) v.value<QDBusArgument>() >> list;
        QString desc;
        for (const auto& s : list)
            if (s.id == "toggle") desc = s.options.value(QStringLiteral("trigger_description")).toString();
        Log::info(QStringLiteral("Global hotkey bound: requested %1, desktop reports '%2'").arg(key, desc));
        if (desc.isEmpty()) {
            // KDE registers the action but leaves it unassigned until the user confirms a key.
            emit failed(QStringLiteral("No hotkey assigned - set it in System Settings > Shortcuts > AutoClicker"));
            return;
        }
        emit bound(desc);
    });
    rq->setParent(this);
    const PortalShortcutList shortcuts{
        {QStringLiteral("toggle"), {{"description", QStringLiteral("Start/Stop clicking")}, {"preferred_trigger", key}}}};
    const QVariantMap opt{{"handle_token", rq->token()}};
    rq->call(kGS, QStringLiteral("BindShortcuts"),
             {QVariant::fromValue(QDBusObjectPath(session_)), QVariant::fromValue(shortcuts), QString(), opt},
             [this](const QString& e) { Log::warn(e); emit failed(kUnavailable); });
}

void PortalHotkey::onActivated(const QDBusObjectPath& session, const QString& id, qulonglong, const QVariantMap&)
{
    if (session.path() == session_ && id == "toggle") emit activated();
}
