// Safe click target: counts presses per button and measures how long each press is held.
#include <QApplication>
#include <QElapsedTimer>
#include <QLabel>
#include <QMouseEvent>
#include <QTextStream>
#include <QVBoxLayout>
#include <QWidget>

class Target : public QWidget {
public:
    Target()
    {
        setWindowTitle("clicktest");
        resize(420, 300);
        label_ = new QLabel(this);
        label_->setAlignment(Qt::AlignCenter);
        label_->setAttribute(Qt::WA_TransparentForMouseEvents);
        auto* l = new QVBoxLayout(this);
        l->addWidget(label_);
        timer_.start();
        update();
    }
protected:
    void mousePressEvent(QMouseEvent* e) override
    {
        const int i = idx(e->button());
        if (i < 0) return;
        ++count_[i];
        pressedAt_[i] = timer_.elapsed();
        if (first_ < 0) first_ = pressedAt_[i];
        last_ = pressedAt_[i];
        down_[i] = true;
        update();
    }
    void mouseReleaseEvent(QMouseEvent* e) override
    {
        const int i = idx(e->button());
        if (i < 0) return;
        lastHold_[i] = timer_.elapsed() - pressedAt_[i];
        holdSum_[i] += lastHold_[i];
        down_[i] = false;
        update();
    }
    void update()
    {
        static const char* n[3] = {"Left", "Right", "Middle"};
        QString t;
        for (int i = 0; i < 3; ++i)
            t += QString("%1: %2 clicks, last hold %3 ms, avg hold %4 ms%5\n")
                     .arg(n[i]).arg(count_[i]).arg(lastHold_[i])
                     .arg(count_[i] ? holdSum_[i] / count_[i] : 0)
                     .arg(down_[i] ? "  [HELD]" : "");
        if (first_ >= 0) t += QString("span first->last press: %1 ms").arg(last_ - first_);
        label_->setText(t);
        QTextStream(stdout) << t.simplified() << Qt::endl;
    }
private:
    static int idx(Qt::MouseButton b) { return b == Qt::LeftButton ? 0 : b == Qt::RightButton ? 1 : b == Qt::MiddleButton ? 2 : -1; }
    QLabel* label_;
    QElapsedTimer timer_;
    long count_[3] = {}, holdSum_[3] = {};
    qint64 pressedAt_[3] = {}, lastHold_[3] = {}, first_ = -1, last_ = 0;
    bool down_[3] = {};
};

int main(int argc, char** argv)
{
    QApplication a(argc, argv);
    Target t;
    t.show();
    return a.exec();
}
