#include "Clicker.h"

#include "Log.h"
#include "backend/InputBackend.h"

#include <QMetaObject>
#include <algorithm>
#include <chrono>
#include <cmath>

using namespace std::chrono;

Clicker::~Clicker()
{
    requestStop();
    join();
}

void Clicker::start(const RunParams& p, InputBackend* backend)
{
    join();
    stop_ = false;
    running_ = true;
    thread_ = std::thread(&Clicker::run, this, p, backend);
}

void Clicker::requestStop()
{
    {
        std::lock_guard lock(mutex_);
        stop_ = true;
    }
    cv_.notify_all();
}

void Clicker::join()
{
    if (thread_.joinable()) thread_.join();
}

bool Clicker::waitStop(int ms)
{
    std::unique_lock lock(mutex_);
    return cv_.wait_for(lock, milliseconds(ms), [this] { return stop_.load(); });
}

void Clicker::run(RunParams p, InputBackend* backend)
{
    static const char* names[3] = {"Left", "Right", "Middle"};

    // Countdown
    const auto c0 = steady_clock::now();
    for (;;) {
        const long left = p.delayMs - long(duration_cast<milliseconds>(steady_clock::now() - c0).count());
        if (left <= 0) break;
        emit status(QStringLiteral("Starting in %1s...").arg(int(std::ceil(left / 1000.0))));
        if (waitStop(int(std::min(100L, left)))) break;
    }

    Log::info(QStringLiteral("Run started: button=%1, interval=%2 ms, hold=%3 ms, delay=%4 ms, duration=%5")
                  .arg(names[p.button]).arg(p.intervalMs).arg(p.holdMs).arg(p.delayMs)
                  .arg(p.durationMs > 0 ? QString::number(p.durationMs) + " ms" : QStringLiteral("unlimited")));
    if (p.holdMs >= p.intervalMs)
        Log::warn(QStringLiteral("Hold time is not shorter than the interval; effective rate is lower than set."));

    const int waitMs = std::max(1, p.intervalMs - p.holdMs);
    QString error;
    QString reason = QStringLiteral("user");
    long clicks = 0;
    const auto t0 = steady_clock::now();
    auto elapsedMs = [&] { return duration_cast<milliseconds>(steady_clock::now() - t0).count(); };

    qint64 activeMs = 0;
    if (!stop_) {
        emit clickingStarted(duration_cast<nanoseconds>(t0.time_since_epoch()).count());
        emit status(QStringLiteral("Clicking..."));
        for (;;) {
            if (p.durationMs > 0 && elapsedMs() >= p.durationMs) { reason = QStringLiteral("duration limit"); break; }
            if (!backend->down(p.button)) {
                error = QStringLiteral("Could not send the click (the desktop refused it)");
                Log::error(QStringLiteral("Button down failed"));
                reason = QStringLiteral("error");
                break;
            }
            if (p.holdMs > 0) std::this_thread::sleep_for(milliseconds(p.holdMs));
            if (!backend->up(p.button))  // ALWAYS release, even when a stop was requested
                Log::warn(QStringLiteral("Button up failed"));
            ++clicks;
            if (clicks == 1) Log::info(QStringLiteral("First click sent OK, foreground: n/a"));
            if (clicks % 10 == 0) emit status(QStringLiteral("Clicking... %1 clicks").arg(clicks));
            if (clicks % 500 == 0) Log::info(QStringLiteral("%1 clicks sent, foreground: n/a").arg(clicks));
            if (waitStop(waitMs)) break;
        }
        activeMs = elapsedMs();
    }

    Log::info(QStringLiteral("Run ended: %1 clicks in %2 s, stopped by %3")
                  .arg(clicks).arg(activeMs / 1000.0, 0, 'f', 1).arg(reason));
    running_ = false;
    emit finished(error.isEmpty() ? QStringLiteral("Stopped (%1 clicks)").arg(clicks) : error, activeMs);
}
