#pragma once
#include <QMainWindow>
#include <QPoint>
#include <QString>

class QLabel;
class QListWidget;
class QPlainTextEdit;
class QPushButton;
class QStackedWidget;
class QTermWidget;
class QVBoxLayout;
class QWidget;

class BuilderWindow : public QMainWindow {
    Q_OBJECT
public:
    explicit BuilderWindow(QWidget *parent = nullptr);
    void showPage(const QString &page);
    void showState(const QString &state);
    bool saveShot(const QString &path);

protected:
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseDoubleClickEvent(QMouseEvent *event) override;
    void changeEvent(QEvent *event) override;

private:
    QWidget *makeTitleBar();
    QWidget *makeSidebar();
    QWidget *makeHome();
    QWidget *makeChat();
    QWidget *makeTerminal();
    QWidget *makeErrors();
    QWidget *makeSettings();
    QWidget *makeCallBar();
    QPushButton *navButton(const QString &label);
    void applyTheme();
    void setNav(const QString &page);

    QWidget *titleBar_ = nullptr;
    QStackedWidget *pages_ = nullptr;
    QListWidget *errors_ = nullptr;
    QPlainTextEdit *chat_ = nullptr;
    QTermWidget *term_ = nullptr;
    QLabel *status_ = nullptr;
    QLabel *errorCount_ = nullptr;
    QWidget *callBar_ = nullptr;
    QWidget *confirm_ = nullptr;
    QPushButton *wakeButton_ = nullptr;
    QLabel *connectStatus_ = nullptr;
    QPoint dragPos_;
    QString page_ = "home";
    bool botAwake_ = false;
    void refreshWake();
    void toggleWake();
};
