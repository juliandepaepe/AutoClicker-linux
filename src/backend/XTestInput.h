#pragma once
#include "backend/InputBackend.h"

// X11 sessions only: XTest fake button events. One Display per thread.
class XTestInput : public InputBackend {
public:
    bool init(QString& err) override;
    bool down(int btn) override;
    bool up(int btn) override;
    QString name() const override { return QStringLiteral("XTest"); }
};
