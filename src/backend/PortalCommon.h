#pragma once
#include <QDBusConnection>
#include <QObject>
#include <QVariantMap>
#include <functional>

namespace Portal {
using ResponseCb = std::function<void(uint response, const QVariantMap& results)>;

// Dedicated session-bus connection, so the app-ID registration is the first portal call on it
// (Qt itself may already have talked to portals on the default connection).
QDBusConnection bus();
QString service();
QString objectPath();
QString newToken();
uint version(const QString& iface);  // 0 = not available
bool registerApp(const QString& appId, QString& err);
QString sessionFromResults(const QVariantMap& results);
}

// One portal Request: subscribes to Response *before* the call is made.
class PortalRequest : public QObject {
    Q_OBJECT
public:
    explicit PortalRequest(Portal::ResponseCb cb);
    QString token() const { return token_; }
    void cancel();
    // Calls iface.method(args) asynchronously; on a D-Bus call error, cancels and calls onError.
    void call(const QString& iface, const QString& method, const QVariantList& args,
              std::function<void(const QString&)> onError);
public slots:
    void onResponse(uint response, const QVariantMap& results);
private:
    QString token_;
    QString path_;
    Portal::ResponseCb cb_;
    bool done_ = false;
};
