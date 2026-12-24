#pragma once
#include "backend/InputBackend.h"
#include <QObject>
#include <atomic>

struct Settings;

// Clicks through org.freedesktop.portal.RemoteDesktop (Wayland).
class PortalInput : public QObject, public InputBackend {
    Q_OBJECT
public:
    explicit PortalInput(Settings* settings, QObject* parent = nullptr);
    bool init(QString& err) override;
    void prepare(std::function<void(bool ok, const QString& err)> done) override;
    bool down(int btn) override;
    bool up(int btn) override;
    void shutdown() override;
    QString name() const override { return QStringLiteral("xdg-desktop-portal RemoteDesktop"); }
private slots:
    void onSessionClosed();
private:
    bool notify(int btn, uint state);
    void selectDevices(std::function<void(bool, const QString&)> done);
    void startSession(std::function<void(bool, const QString&)> done);
    void fail(std::function<void(bool, const QString&)> done, const QString& status, const QString& logMsg);

    Settings* settings_;
    QString session_;
    uint version_ = 0;
    bool busy_ = false;
    std::atomic<bool> ready_{false};
};
