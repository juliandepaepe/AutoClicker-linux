#include "Log.h"

#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QMutex>
#include <atomic>

namespace {
QMutex g_mutex;
QString g_path;
std::atomic<int> g_nextThread{1};
thread_local int t_thread = 0;
constexpr qint64 kMaxSize = 512 * 1024;

void write(const char* level, const QString& msg) noexcept
{
    try {
        if (t_thread == 0) t_thread = g_nextThread++;
        QMutexLocker lock(&g_mutex);
        if (g_path.isEmpty()) return;
        QFileInfo fi(g_path);
        if (fi.exists() && fi.size() >= kMaxSize) {
            QFile::remove(g_path + ".1");
            QFile::rename(g_path, g_path + ".1");
        }
        QFile f(g_path);
        if (!f.open(QIODevice::Append | QIODevice::Text)) return;
        const QString line = QStringLiteral("%1 [%2] [T%3] %4\n")
            .arg(QDateTime::currentDateTime().toString(QStringLiteral("yyyy-MM-dd HH:mm:ss.zzz")),
                 QString::fromLatin1(level), QString::number(t_thread), msg);
        f.write(line.toUtf8());
    } catch (...) {
        // Logging must never throw.
    }
}
}

namespace Log {
void init(const QString& path)
{
    QDir().mkpath(QFileInfo(path).absolutePath());
    QMutexLocker lock(&g_mutex);
    g_path = path;
}
void info(const QString& m) { write("INFO ", m); }
void warn(const QString& m) { write("WARN ", m); }
void error(const QString& m) { write("ERROR", m); }
}
