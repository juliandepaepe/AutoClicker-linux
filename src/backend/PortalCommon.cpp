#include "backend/PortalCommon.h"

#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QRandomGenerator>
#include <atomic>

namespace Portal {
QDBusConnection bus()
{
    static const QString name = QStringLiteral("autoclicker-portal");
    QDBusConnection c(name);
    if (!c.isConnected()) c = QDBusConnection::connectToBus(QDBusConnection::SessionBus, name);
    return c;
}
QString service() { return QStringLiteral("org.freedesktop.portal.Desktop"); }
QString objectPath() { return QStringLiteral("/org/freedesktop/portal/desktop"); }

QString newToken()
{
    static std::atomic<uint> n{0};
    return QStringLiteral("autoclicker_%1_%2").arg(++n).arg(QRandomGenerator::global()->bounded(1u << 30));
}

uint version(const QString& iface)
{
    QDBusMessage m = QDBusMessage::createMethodCall(service(), objectPath(),
        QStringLiteral("org.freedesktop.DBus.Properties"), QStringLiteral("Get"));
    m << iface << QStringLiteral("version");
    const QDBusMessage r = bus().call(m, QDBus::Block, 3000);
    if (r.type() != QDBusMessage::ReplyMessage || r.arguments().isEmpty()) return 0;
    return r.arguments().first().value<QDBusVariant>().variant().toUInt();
}

bool registerApp(const QString& appId, QString& err)
{
    QDBusMessage m = QDBusMessage::createMethodCall(service(), objectPath(),
        QStringLiteral("org.freedesktop.host.portal.Registry"), QStringLiteral("Register"));
    m << appId << QVariantMap{};
    const QDBusMessage r = bus().call(m, QDBus::Block, 3000);
    if (r.type() == QDBusMessage::ReplyMessage) return true;
    err = r.errorName() + ": " + r.errorMessage();
    return false;
}

QString sessionFromResults(const QVariantMap& results)
{
    const QVariant v = results.value(QStringLiteral("session_handle"));
    if (v.canConvert<QDBusObjectPath>() && v.metaType() == QMetaType::fromType<QDBusObjectPath>())
        return v.value<QDBusObjectPath>().path();
    return v.toString();
}
}

PortalRequest::PortalRequest(Portal::ResponseCb cb) : cb_(std::move(cb))
{
    token_ = Portal::newToken();
    QString sender = Portal::bus().baseService();
    sender.remove(0, 1);  // leading ':'
    sender.replace('.', '_');
    path_ = QStringLiteral("/org/freedesktop/portal/desktop/request/%1/%2").arg(sender, token_);
    Portal::bus().connect(Portal::service(), path_, QStringLiteral("org.freedesktop.portal.Request"),
                          QStringLiteral("Response"), this, SLOT(onResponse(uint,QVariantMap)));
}

void PortalRequest::cancel()
{
    if (done_) return;
    done_ = true;
    Portal::bus().disconnect(Portal::service(), path_, QStringLiteral("org.freedesktop.portal.Request"),
                             QStringLiteral("Response"), this, SLOT(onResponse(uint,QVariantMap)));
    deleteLater();
}

void PortalRequest::call(const QString& iface, const QString& method, const QVariantList& args,
                         std::function<void(const QString&)> onError)
{
    QDBusMessage m = QDBusMessage::createMethodCall(Portal::service(), Portal::objectPath(), iface, method);
    m.setArguments(args);
    auto* w = new QDBusPendingCallWatcher(Portal::bus().asyncCall(m, 120000), this);
    connect(w, &QDBusPendingCallWatcher::finished, this, [this, onError, method](QDBusPendingCallWatcher* w) {
        w->deleteLater();
        if (w->isError() && !done_) {
            const QString e = method + ": " + w->error().message();
            cancel();
            onError(e);
        }
    });
}

void PortalRequest::onResponse(uint response, const QVariantMap& results)
{
    if (done_) return;
    auto cb = cb_;
    cancel();
    cb(response, results);
}
