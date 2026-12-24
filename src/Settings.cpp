#include "Settings.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QSaveFile>
#include <QStandardPaths>
#include <QStringList>
#include <algorithm>
#include <cmath>

namespace {
double clampRound(double v, double lo, double hi, int decimals)
{
    if (!std::isfinite(v)) v = lo;
    v = std::clamp(v, lo, hi);
    const double f = std::pow(10.0, decimals);
    return std::round(v * f) / f;
}

// Invariant formatting: always '.', no trailing zeros (matches the Windows file).
QString fmt(double v, int decimals)
{
    QString s = QString::number(v, 'f', decimals);
    if (s.contains('.')) {
        while (s.endsWith('0')) s.chop(1);
        if (s.endsWith('.')) s.chop(1);
    }
    return s;
}
}

QString Settings::path()
{
    QString base = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    if (base.isEmpty()) base = QDir::homePath() + "/.config";
    return base + "/AutoClicker/settings.ini";
}

void Settings::load()
{
    QFile f(path());
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) return;
    const QStringList lines = QString::fromUtf8(f.readAll()).split('\n');
    for (const QString& raw : lines) {
        const QString line = raw.trimmed();
        const int eq = line.indexOf('=');
        if (eq <= 0) continue;
        const QString k = line.left(eq).trimmed();
        const QString v = line.mid(eq + 1).trimmed();
        bool ok = false;
        // QString::toDouble/toInt are locale independent (C locale).
        if (k == "Interval") { double d = v.toDouble(&ok); if (ok) interval = clampRound(d, 0.01, 3600, 2); }
        else if (k == "Delay") { double d = v.toDouble(&ok); if (ok) delay = clampRound(d, 0, 3600, 1); }
        else if (k == "Duration") { double d = v.toDouble(&ok); if (ok) duration = int(clampRound(d, 0, 86400, 0)); }
        else if (k == "Hold") { double d = v.toDouble(&ok); if (ok) hold = int(clampRound(d, 0, 1000, 0)); }
        else if (k == "Button") { int i = v.toInt(&ok); if (ok && i >= 0 && i <= 2) button = i; }
        else if (k == "Hotkey") { int i = v.toInt(&ok); if (ok && i >= 0 && i <= 11) hotkey = i; }
        else if (k == "RestoreToken") { restoreToken = v; }
    }
}

bool Settings::save() const
{
    const QString p = path();
    QDir().mkpath(QFileInfo(p).absolutePath());
    QSaveFile f(p);
    if (!f.open(QIODevice::WriteOnly | QIODevice::Text)) return false;
    QStringList out{
        "Interval=" + fmt(interval, 2),
        "Delay=" + fmt(delay, 1),
        "Duration=" + QString::number(duration),
        "Button=" + QString::number(button),
        "Hotkey=" + QString::number(hotkey),
        "Hold=" + QString::number(hold),
    };
    if (!restoreToken.isEmpty()) out << "RestoreToken=" + restoreToken;
    f.write((out.join('\n') + '\n').toUtf8());
    return f.commit();
}
