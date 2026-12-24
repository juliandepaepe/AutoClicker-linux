#pragma once
#include "Clicker.h"
#include <QWidget>

class QComboBox;
class QDoubleSpinBox;
class QLabel;
class QPushButton;
class QSpinBox;
class HotkeyBackend;
struct InputBackend;
struct Settings;

class MainWindow : public QWidget {
    Q_OBJECT
public:
    MainWindow(Settings& settings, InputBackend* input, HotkeyBackend* hotkey, QWidget* parent = nullptr);
protected:
    void closeEvent(QCloseEvent* e) override;
private:
    void toggle();
    void startRun();
    void setRunningUi(bool running);
    void saveSettings();
    void rebindHotkey();
    void setStatus(const QString& s);

    Settings& settings_;
    InputBackend* input_;
    HotkeyBackend* hotkey_;
    Clicker clicker_;
    bool waiting_ = false;
    bool running_ = false;
    QString hotkeyText_;

    QDoubleSpinBox* interval_;
    QDoubleSpinBox* delay_;
    QSpinBox* duration_;
    QSpinBox* hold_;
    QComboBox* button_;
    QComboBox* hotkeyCombo_;
    QPushButton* toggleBtn_;
    QLabel* status_;
};
