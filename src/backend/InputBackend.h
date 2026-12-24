#pragma once
#include <QString>
#include <functional>

// btn: 0 = Left, 1 = Right, 2 = Middle. down()/up() are called from the worker thread.
struct InputBackend {
    virtual bool init(QString& err) = 0;
    // Asynchronous preparation on the GUI thread (e.g. the portal consent dialog).
    // Default: synchronous init().
    virtual void prepare(std::function<void(bool ok, const QString& err)> done)
    {
        QString err;
        const bool ok = init(err);
        done(ok, err);
    }
    virtual bool down(int btn) = 0;
    virtual bool up(int btn) = 0;
    virtual void shutdown() {}
    virtual QString name() const = 0;
    virtual ~InputBackend() = default;
};
