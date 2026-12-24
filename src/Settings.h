#pragma once
#include <QString>

struct Settings {
    double interval = 1.0;  // seconds, 0.01..3600, 2 decimals
    double delay = 3.0;     // seconds, 0..3600, 1 decimal
    int duration = 0;       // seconds, 0..86400, 0 = no limit
    int hold = 30;          // ms, 0..1000
    int button = 0;         // 0 Left, 1 Right, 2 Middle
    int hotkey = 5;         // 0 = F1 .. 11 = F12
    QString restoreToken;   // Linux only: RemoteDesktop portal restore token

    static QString path();
    void load();
    bool save() const;
};
