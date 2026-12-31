#include "window.h"
#include <QApplication>
#include <QCommandLineParser>
#include <QDir>
#include <QTimer>

int main(int argc, char **argv) {
    QApplication app(argc, argv);
    app.setApplicationName("Dank Builder");
    app.setDesktopFileName("dank-builder");
    QCommandLineParser parser;
    parser.addHelpOption();
    QCommandLineOption shot("screenshot-dir", "Write UI screenshots", "dir");
    QCommandLineOption page("page", "Open a page", "name", "home");
    QCommandLineOption state("state", "Open a UI state", "name");
    parser.addOption(shot);
    parser.addOption(page);
    parser.addOption(state);
    parser.process(app);
    BuilderWindow window;
    window.showPage(parser.value(page));
    if (parser.isSet(state)) {
        window.showState(parser.value(state));
    }
    window.show();
    if (parser.isSet(shot)) {
        const QString dir = parser.value(shot);
        QDir().mkpath(dir);
        const QStringList pages = {"home", "chat", "projects", "memory", "settings", "mcp", "connect"};
        const QStringList states = {"empty", "loading", "active", "success", "confirm", "error", "call", "compact", "stderr"};
        QApplication::processEvents();
        for (const QString &name : pages) {
            window.showPage(name);
            window.saveShot(dir + "/" + name + ".png");
        }
        for (const QString &name : states) {
            window.showState(name);
            window.saveShot(dir + "/state-" + name + ".png");
        }
        window.showPage("connect");
        window.saveShot(dir + "/connect-bot.png");
        window.resize(1024, 640);
        window.showPage("home");
        window.saveShot(dir + "/min-home.png");
        return 0;
    }
    return app.exec();
}
