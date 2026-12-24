#pragma once
#include <QObject>
#include <atomic>
#include <condition_variable>
#include <mutex>
#include <thread>

struct InputBackend;

struct RunParams {
    int intervalMs = 1000;
    int delayMs = 3000;
    int durationMs = 0;  // 0 = unlimited
    int holdMs = 30;
    int button = 0;
};

// Click loop on a worker thread; never on the GUI thread.
class Clicker : public QObject {
    Q_OBJECT
public:
    ~Clicker() override;
    bool running() const { return running_; }
    void start(const RunParams& p, InputBackend* backend);
    void requestStop();
    void join();
signals:
    void status(const QString& text);
    void clickingStarted(qint64 startNs);  // steady_clock time; the start delay is over
    void finished(const QString& finalStatus, qint64 activeMs);
private:
    void run(RunParams p, InputBackend* backend);
    bool waitStop(int ms);  // true if a stop was requested
    std::thread thread_;
    std::mutex mutex_;
    std::condition_variable cv_;
    std::atomic<bool> stop_{false};
    std::atomic<bool> running_{false};
};
