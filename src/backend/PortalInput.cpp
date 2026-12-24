#include "backend/PortalInput.h"

#include "Log.h"
#include "Settings.h"
#include "backend/PortalCommon.h"

#include <QDBusMessage>
#include <QDBusObjectPath>

namespace {
const QString kRD = QStringLiteral("org.freedesktop.portal.RemoteDesktop");
constexpr int kEvdev[3] = {0x110, 0x111, 0x112};  // BTN_LEFT, BTN_RIGHT, BTN_MIDDLE
constexpr uint kPointer = 2;
}

PortalInput::PortalInput(Settings* settings, QObject* parent) : QObject(parent), settings_(settings) {}

bool PortalInput::init(QString& err)
{
    version_ = Portal::version(kRD);
    if (version_ == 0) { err = QStringLiteral("Remote desktop portal not available"); return false; }
    return true;
}

void PortalInput::fail(std::function<void(bool, const QString&)> done, const QString& status, const QString& logMsg)
{
    Log::warn(logMsg);
    busy_ = false;
    if (!session_.isEmpty()) shutdown();
    done(false, status);
}

void PortalInput::prepare(std::function<void(bool ok, const QString& err)> done)
{
    if (ready_) { done(true, {}); return; }
    if (busy_) return;
    QString err;
    if (version_ == 0 && !init(err)) { Log::error(err); done(false, err); return; }
    busy_ = true;

    auto* rq = new PortalRequest([this, done](uint r, const QVariantMap& res) {
        if (r != 0) { fail(done, QStringLiteral("Remote desktop portal error"), QStringLiteral("CreateSession response %1").arg(r)); return; }
        session_ = Portal::sessionFromResults(res);
        Portal::bus().connect(Portal::service(), session_, QStringLiteral("org.freedesktop.portal.Session"),
                              QStringLiteral("Closed"), this, SLOT(onSessionClosed()));
        selectDevices(done);
    });
    rq->setParent(this);
    const QVariantMap opt{{"handle_token", rq->token()}, {"session_handle_token", Portal::newToken()}};
    rq->call(kRD, QStringLiteral("CreateSession"), {opt}, [this, done](const QString& e) {
        fail(done, QStringLiteral("Remote desktop portal error"), e);
    });
}

void PortalInput::selectDevices(std::function<void(bool, const QString&)> done)
{
    auto* rq = new PortalRequest([this, done](uint r, const QVariantMap&) {
        if (r != 0) {
            fail(done, r == 1 ? QStringLiteral("Permission denied - clicking is not possible")
                              : QStringLiteral("Remote desktop portal error"),
                 QStringLiteral("SelectDevices response %1").arg(r));
            return;
        }
        startSession(done);
    });
    rq->setParent(this);
    QVariantMap opt{{"handle_token", rq->token()}, {"types", QVariant::fromValue(kPointer)}};
    if (version_ >= 2) {
        opt.insert("persist_mode", QVariant::fromValue(uint(2)));
        if (!settings_->restoreToken.isEmpty()) opt.insert("restore_token", settings_->restoreToken);
    }
    rq->call(kRD, QStringLiteral("SelectDevices"), {QVariant::fromValue(QDBusObjectPath(session_)), opt},
             [this, done](const QString& e) { fail(done, QStringLiteral("Remote desktop portal error"), e); });
}

void PortalInput::startSession(std::function<void(bool, const QString&)> done)
{
    auto* rq = new PortalRequest([this, done](uint r, const QVariantMap& res) {
        if (r != 0) {
            fail(done, r == 1 ? QStringLiteral("Permission denied - clicking is not possible")
                              : QStringLiteral("Remote desktop portal error"),
                 QStringLiteral("Start response %1 (1 = cancelled by user)").arg(r));
            return;
        }
        const QString tok = res.value(QStringLiteral("restore_token")).toString();
        if (!tok.isEmpty()) {
            // Tokens are single-use: always store the newest one right away.
            settings_->restoreToken = tok;
            if (!settings_->save()) Log::warn(QStringLiteral("Saving restore token failed"));
        }
        const uint devices = res.value(QStringLiteral("devices")).toUInt();
        if (!(devices & kPointer)) {
            fail(done, QStringLiteral("Permission denied - clicking is not possible"),
                 QStringLiteral("Portal granted devices=%1, no pointer").arg(devices));
            return;
        }
        busy_ = false;
        ready_ = true;
        Log::info(QStringLiteral("RemoteDesktop session started (devices=%1, restore token %2)")
                      .arg(devices).arg(tok.isEmpty() ? "none" : "saved"));
        done(true, {});
    });
    rq->setParent(this);
    const QVariantMap opt{{"handle_token", rq->token()}};
    rq->call(kRD, QStringLiteral("Start"), {QVariant::fromValue(QDBusObjectPath(session_)), QString(), opt},
             [this, done](const QString& e) { fail(done, QStringLiteral("Remote desktop portal error"), e); });
}

bool PortalInput::notify(int btn, uint state)
{
    if (!ready_ || btn < 0 || btn > 2) return false;
    QDBusMessage m = QDBusMessage::createMethodCall(Portal::service(), Portal::objectPath(), kRD,
                                                    QStringLiteral("NotifyPointerButton"));
    m << QVariant::fromValue(QDBusObjectPath(session_)) << QVariantMap{} << kEvdev[btn] << state;
    m.setAutoStartService(false);
    return Portal::bus().send(m);  // fire and forget, never block in the click loop
}

bool PortalInput::down(int btn) { return notify(btn, 1); }
bool PortalInput::up(int btn) { return notify(btn, 0); }

void PortalInput::onSessionClosed()
{
    Log::warn(QStringLiteral("RemoteDesktop session was closed by the desktop"));
    ready_ = false;
    session_.clear();
}

void PortalInput::shutdown()
{
    ready_ = false;
    if (session_.isEmpty()) return;
    Portal::bus().disconnect(Portal::service(), session_, QStringLiteral("org.freedesktop.portal.Session"),
                             QStringLiteral("Closed"), this, SLOT(onSessionClosed()));
    QDBusMessage m = QDBusMessage::createMethodCall(Portal::service(), session_,
                                                    QStringLiteral("org.freedesktop.portal.Session"), QStringLiteral("Close"));
    Portal::bus().call(m, QDBus::Block, 2000);
    Log::info(QStringLiteral("RemoteDesktop session closed"));
    session_.clear();
}
