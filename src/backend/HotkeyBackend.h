#pragma once
#include <QObject>
#include <QString>

// fkeyIndex: 0 = F1 .. 11 = F12
class HotkeyBackend : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;
    // Returns false (with err) on immediate failure. Asynchronous backends report later via bound()/failed().
    virtual bool bind(int fkeyIndex, QString& err) = 0;
    virtual QString name() const = 0;
signals:
    void activated();
    void bound(const QString& triggerDescription);
    void failed(const QString& message);
};
