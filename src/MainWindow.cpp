#include "MainWindow.h"

#include "Log.h"
#include "Settings.h"
#include "backend/HotkeyBackend.h"
#include "backend/InputBackend.h"

#include <QCloseEvent>
#include <QComboBox>
#include <QDoubleSpinBox>
#include <QFormLayout>
#include <QLabel>
#include <QPushButton>
#include <QSpinBox>
#include <QVBoxLayout>
#include <chrono>
#include <cmath>

MainWindow::MainWindow(Settings& settings, InputBackend* input, HotkeyBackend* hotkey, QWidget* parent)
    : QWidget(parent, Qt::Window | Qt::WindowStaysOnTopHint), settings_(settings), input_(input), hotkey_(hotkey)
{
    setWindowTitle(QStringLiteral("AutoClicker"));

    auto dspin = [this](double lo, double hi, double step, int dec, double val) {
        auto* s = new QDoubleSpinBox(this);
        s->setRange(lo, hi); s->setSingleStep(step); s->setDecimals(dec); s->setValue(val);
        return s;
    };
    auto ispin = [this](int lo, int hi, int step, int val) {
        auto* s = new QSpinBox(this);
        s->setRange(lo, hi); s->setSingleStep(step); s->setValue(val);
        return s;
    };
    interval_ = dspin(0.01, 3600, 0.1, 2, settings_.interval);
    delay_ = dspin(0, 3600, 0.1, 1, settings_.delay);
    duration_ = ispin(0, 86400, 1, settings_.duration);
    hold_ = ispin(0, 1000, 5, settings_.hold);
    button_ = new QComboBox(this);
    button_->addItems({"Left", "Right", "Middle"});
    button_->setCurrentIndex(settings_.button);
    hotkeyCombo_ = new QComboBox(this);
    for (int i = 1; i <= 12; ++i) hotkeyCombo_->addItem(QStringLiteral("F%1").arg(i));
    hotkeyCombo_->setCurrentIndex(settings_.hotkey);
    hotkeyText_ = hotkeyCombo_->currentText();

    auto* form = new QFormLayout;
    form->addRow(QStringLiteral("Click interval (sec):"), interval_);
    form->addRow(QStringLiteral("Start delay (sec):"), delay_);
    form->addRow(QStringLiteral("Active for (sec, 0 = no limit):"), duration_);
    form->addRow(QStringLiteral("Hold button (ms):"), hold_);
    form->addRow(QStringLiteral("Mouse button:"), button_);
    form->addRow(QStringLiteral("Start/Stop hotkey:"), hotkeyCombo_);

    toggleBtn_ = new QPushButton(QStringLiteral("Start"), this);
    toggleBtn_->setMinimumHeight(32);
    status_ = new QLabel(QStringLiteral("Stopped"), this);
    status_->setAlignment(Qt::AlignCenter);
    activeTime_ = new QLabel(this);
    activeTime_->setAlignment(Qt::AlignCenter);
    showActiveTime(0);

    auto* lay = new QVBoxLayout(this);
    lay->addLayout(form);
    lay->addWidget(toggleBtn_);
    lay->addWidget(status_);
    lay->addWidget(activeTime_);
    lay->setSizeConstraint(QLayout::SetFixedSize);

    connect(interval_, &QDoubleSpinBox::valueChanged, this, &MainWindow::saveSettings);
    connect(delay_, &QDoubleSpinBox::valueChanged, this, &MainWindow::saveSettings);
    connect(duration_, &QSpinBox::valueChanged, this, &MainWindow::saveSettings);
    connect(hold_, &QSpinBox::valueChanged, this, &MainWindow::saveSettings);
    connect(button_, &QComboBox::currentIndexChanged, this, &MainWindow::saveSettings);
    connect(hotkeyCombo_, &QComboBox::currentIndexChanged, this, [this] {
        saveSettings();
        rebindHotkey();
    });
    connect(toggleBtn_, &QPushButton::clicked, this, &MainWindow::toggle);

    connect(&clicker_, &Clicker::status, this, &MainWindow::setStatus);  // queued from the worker thread
    connect(&clicker_, &Clicker::finished, this, [this](const QString& s, qint64 activeMs) {
        clicker_.join();
        activeTimer_.stop();
        showActiveTime(activeMs);  // exact time measured by the worker
        running_ = false;
        setRunningUi(false);
        setStatus(s);
    });

    // The worker reports when clicking really starts, so the start delay is not counted.
    connect(&clicker_, &Clicker::clickingStarted, this, [this](qint64 startNs) {
        activeStartNs_ = startNs;
        activeTimer_.start(100);
    });
    connect(&activeTimer_, &QTimer::timeout, this, [this] {
        using namespace std::chrono;
        const auto now = duration_cast<nanoseconds>(steady_clock::now().time_since_epoch()).count();
        showActiveTime((now - activeStartNs_) / 1000000);
    });

    if (hotkey_) {
        connect(hotkey_, &HotkeyBackend::activated, this, &MainWindow::toggle);
        connect(hotkey_, &HotkeyBackend::bound, this, [this](const QString& desc) {
            hotkeyText_ = desc;
            if (desc.compare(hotkeyCombo_->currentText(), Qt::CaseInsensitive) != 0 && !running_)
                setStatus(QStringLiteral("Hotkey set by desktop: %1").arg(desc));
            if (running_) toggleBtn_->setText(QStringLiteral("Stop (%1)").arg(hotkeyText_));
        });
        connect(hotkey_, &HotkeyBackend::failed, this, [this](const QString& msg) {
            Log::warn(QStringLiteral("Hotkey: %1").arg(msg));
            if (!running_) setStatus(msg);
        });
        rebindHotkey();
    }
}

void MainWindow::setStatus(const QString& s) { status_->setText(s); }

void MainWindow::showActiveTime(qint64 ms)
{
    const qint64 sec = ms / 1000;
    activeTime_->setText(QStringLiteral("Active: %1 min %2 sec (%3 seconds)").arg(sec / 60).arg(sec % 60).arg(sec));
}

void MainWindow::rebindHotkey()
{
    hotkeyText_ = hotkeyCombo_->currentText();
    QString err;
    if (!hotkey_->bind(hotkeyCombo_->currentIndex(), err)) {
        Log::warn(QStringLiteral("Hotkey %1 could not be registered: %2").arg(hotkeyText_, err));
        setStatus(err);
    } else {
        Log::info(QStringLiteral("Hotkey %1 requested via %2").arg(hotkeyText_, hotkey_->name()));
    }
}

void MainWindow::saveSettings()
{
    settings_.interval = interval_->value();
    settings_.delay = delay_->value();
    settings_.duration = duration_->value();
    settings_.hold = hold_->value();
    settings_.button = button_->currentIndex();
    settings_.hotkey = hotkeyCombo_->currentIndex();
    if (!settings_.save()) {
        setStatus(QStringLiteral("Could not save settings"));
        Log::warn(QStringLiteral("Saving settings failed: %1").arg(Settings::path()));
    }
}

void MainWindow::setRunningUi(bool running)
{
    for (QWidget* w : std::initializer_list<QWidget*>{interval_, delay_, duration_, button_, hotkeyCombo_})
        w->setEnabled(!running);  // Hold stays enabled, as in the original
    toggleBtn_->setText(running ? QStringLiteral("Stop (%1)").arg(hotkeyText_) : QStringLiteral("Start"));
}

void MainWindow::toggle()
{
    if (running_) { clicker_.requestStop(); return; }
    if (waiting_) return;
    waiting_ = true;
    setStatus(QStringLiteral("Waiting for permission..."));
    input_->prepare([this](bool ok, const QString& err) {
        waiting_ = false;
        if (!ok) { setStatus(err); return; }
        startRun();
    });
}

void MainWindow::startRun()
{
    RunParams p;
    p.intervalMs = int(std::lround(interval_->value() * 1000));
    p.delayMs = int(std::lround(delay_->value() * 1000));
    p.durationMs = duration_->value() * 1000;
    p.holdMs = hold_->value();
    p.button = button_->currentIndex();
    running_ = true;
    setRunningUi(true);
    showActiveTime(0);
    clicker_.start(p, input_);
}

void MainWindow::closeEvent(QCloseEvent* e)
{
    clicker_.requestStop();
    clicker_.join();  // stops within one interval (hold sleep is at most 1 s)
    input_->shutdown();
    saveSettings();
    e->accept();
}
