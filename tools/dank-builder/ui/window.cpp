#include "window.h"
#include <qtermwidget.h>
#include <QApplication>
#include <QEvent>
#include <QHBoxLayout>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMouseEvent>
#include <QEvent>
#include <QPainter>
#include <QPlainTextEdit>
#include <QPushButton>
#include <QSplitter>
#include <QStackedWidget>
#include <QSvgRenderer>
#include <QVBoxLayout>
#include <QWindow>

static QPixmap iconPixmap(int size) {
    QPixmap pix(size, size);
    pix.fill(Qt::transparent);
    QSvgRenderer renderer(QStringLiteral("/usr/share/icons/hicolor/scalable/apps/dank-builder.svg"));
    if (!renderer.isValid()) {
        QSvgRenderer local(QStringLiteral("assets/icons/dank-builder.svg"));
        QPainter p(&pix);
        local.render(&p);
        return pix;
    }
    QPainter p(&pix);
    renderer.render(&p);
    return pix;
}

BuilderWindow::BuilderWindow(QWidget *parent) : QMainWindow(parent) {
    setWindowFlags(Qt::FramelessWindowHint | Qt::Window);
    setAttribute(Qt::WA_TranslucentBackground, false);
    resize(1280, 800);
    setMinimumSize(1024, 640);
    auto *root = new QWidget(this);
    auto *rootLayout = new QVBoxLayout(root);
    rootLayout->setContentsMargins(0, 0, 0, 0);
    rootLayout->setSpacing(0);
    rootLayout->addWidget(makeTitleBar());
    auto *body = new QWidget(root);
    auto *bodyLayout = new QHBoxLayout(body);
    bodyLayout->setContentsMargins(0, 0, 0, 0);
    bodyLayout->setSpacing(0);
    bodyLayout->addWidget(makeSidebar());
    auto *center = new QWidget(body);
    auto *centerLayout = new QVBoxLayout(center);
    centerLayout->setContentsMargins(24, 16, 24, 16);
    pages_ = new QStackedWidget(center);
    pages_->addWidget(makeHome());
    pages_->addWidget(makeChat());
    pages_->addWidget(makeSettings());
    auto *memory = new QLabel("Memory and saved notes", pages_);
    memory->setObjectName("memoryPage");
    pages_->addWidget(memory);
    auto *projects = new QLabel("Projects", pages_);
    pages_->addWidget(projects);
    centerLayout->addWidget(pages_, 1);
    centerLayout->addWidget(makeCallBar());
    centerLayout->addWidget(makeErrors());
    auto *splitter = new QSplitter(Qt::Horizontal, body);
    splitter->addWidget(center);
    splitter->addWidget(makeTerminal());
    splitter->setStretchFactor(0, 3);
    splitter->setStretchFactor(1, 2);
    bodyLayout->addWidget(splitter, 1);
    rootLayout->addWidget(body, 1);
    setCentralWidget(root);
    applyTheme();
    showPage("home");
}

QWidget *BuilderWindow::makeTitleBar() {
    titleBar_ = new QWidget(this);
    titleBar_->setFixedHeight(48);
    titleBar_->setObjectName("titleBar");
    auto *layout = new QHBoxLayout(titleBar_);
    layout->setContentsMargins(16, 4, 8, 4);
    auto *icon = new QLabel(titleBar_);
    icon->setPixmap(iconPixmap(24));
    auto *name = new QLabel("Dank Builder", titleBar_);
    name->setObjectName("appName");
    status_ = new QLabel("Screen Off  ·  Voice Off", titleBar_);
    status_->setObjectName("status");
    auto *stop = new QPushButton("Stop", titleBar_);
    stop->setObjectName("stop");
    auto *min = new QPushButton("–", titleBar_);
    auto *max = new QPushButton("□", titleBar_);
    auto *close = new QPushButton("×", titleBar_);
    close->setObjectName("close");
    min->setFixedSize(44, 40);
    max->setFixedSize(44, 40);
    close->setFixedSize(44, 40);
    connect(min, &QPushButton::clicked, this, &QWidget::showMinimized);
    connect(max, &QPushButton::clicked, this, [this]() {
        isMaximized() ? showNormal() : showMaximized();
    });
    connect(close, &QPushButton::clicked, this, &QWidget::close);
    layout->addWidget(icon);
    layout->addWidget(name);
    layout->addStretch();
    layout->addWidget(status_);
    auto *connectBot = new QPushButton("Connect Bot", titleBar_);
    connectBot->setObjectName("connectBot");
    wakeButton_ = new QPushButton("Bot Wake-Up", titleBar_);
    wakeButton_->setObjectName("botWake");
    connect(connectBot, &QPushButton::clicked, this, [this]() { showPage("connect"); });
    connect(wakeButton_, &QPushButton::clicked, this, [this]() { toggleWake(); });
    layout->addWidget(connectBot);
    layout->addWidget(wakeButton_);
    layout->addWidget(stop);
    layout->addWidget(min);
    layout->addWidget(max);
    layout->addWidget(close);
    return titleBar_;
}

QPushButton *BuilderWindow::navButton(const QString &label) {
    auto *button = new QPushButton(label);
    button->setCheckable(true);
    button->setMinimumHeight(44);
    button->setObjectName("nav");
    connect(button, &QPushButton::clicked, this, [this, label]() { showPage(label.toLower()); });
    return button;
}

QWidget *BuilderWindow::makeSidebar() {
    auto *side = new QWidget(this);
    side->setFixedWidth(200);
    side->setObjectName("sidebar");
    auto *layout = new QVBoxLayout(side);
    layout->setContentsMargins(12, 12, 12, 12);
    layout->addWidget(navButton("New chat"));
    layout->addWidget(navButton("Chat"));
    layout->addWidget(navButton("Projects"));
    layout->addWidget(navButton("Memory"));
    layout->addStretch();
    layout->addWidget(navButton("Settings"));
    auto *version = new QLabel("0.1.0", side);
    version->setObjectName("muted");
    layout->addWidget(version);
    return side;
}

QWidget *BuilderWindow::makeHome() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    auto *search = new QLineEdit(page);
    search->setPlaceholderText("Search conversations and notes");
    search->setMinimumHeight(48);
    auto *hero = new QWidget(page);
    hero->setObjectName("hero");
    hero->setMinimumHeight(180);
    auto *heroLayout = new QHBoxLayout(hero);
    auto *heroText = new QVBoxLayout();
    auto *title = new QLabel("What do you want to build?", hero);
    title->setObjectName("heroTitle");
    auto *sub = new QLabel("Chat, speak, or ask Dank Builder to use this computer.", hero);
    auto *start = new QPushButton("Start a project", hero);
    start->setObjectName("primary");
    start->setMinimumHeight(44);
    heroText->addWidget(title);
    heroText->addWidget(sub);
    heroText->addWidget(start, 0, Qt::AlignLeft);
    heroText->addStretch();
    auto *heroIcon = new QLabel(hero);
    heroIcon->setPixmap(iconPixmap(72));
    heroLayout->addLayout(heroText, 1);
    heroLayout->addWidget(heroIcon);
    layout->addWidget(search);
    layout->addWidget(hero);
    auto *cards = new QHBoxLayout();
    for (const char *label : {"Look at screen", "Open Brave", "Build a small app"}) {
        auto *card = new QPushButton(label, page);
        card->setMinimumHeight(88);
        card->setObjectName("card");
        cards->addWidget(card);
    }
    layout->addLayout(cards);
    layout->addStretch();
    return page;
}

QWidget *BuilderWindow::makeChat() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    chat_ = new QPlainTextEdit(page);
    chat_->setReadOnly(true);
    chat_->setPlainText("Dank Builder is ready.");
    auto *composer = new QLineEdit(page);
    composer->setPlaceholderText("Message Dank Builder");
    composer->setMinimumHeight(48);
    auto *row = new QHBoxLayout();
    auto *look = new QPushButton("Look at screen", page);
    auto *compact = new QPushButton("Compact", page);
    auto *call = new QPushButton("Call", page);
    call->setObjectName("primary");
    look->setMinimumHeight(44);
    compact->setMinimumHeight(44);
    call->setMinimumHeight(44);
    connect(call, &QPushButton::clicked, this, [this]() { showState("call"); });
    connect(compact, &QPushButton::clicked, this, [this]() { showState("compact"); });
    row->addWidget(look);
    row->addWidget(compact);
    row->addStretch();
    row->addWidget(call);
    layout->addWidget(chat_, 1);
    layout->addLayout(row);
    layout->addWidget(composer);
    confirm_ = new QWidget(page);
    confirm_->setObjectName("confirm");
    confirm_->hide();
    auto *confirmLayout = new QVBoxLayout(confirm_);
    confirmLayout->addWidget(new QLabel("Move the test file to the Trash?", confirm_));
    auto *allow = new QPushButton("Allow once", confirm_);
    auto *cancel = new QPushButton("Cancel", confirm_);
    cancel->setDefault(true);
    confirmLayout->addWidget(allow);
    confirmLayout->addWidget(cancel);
    layout->addWidget(confirm_);
    return page;
}

QWidget *BuilderWindow::makeTerminal() {
    auto *panel = new QWidget(this);
    panel->setObjectName("terminal");
    auto *layout = new QVBoxLayout(panel);
    auto *header = new QHBoxLayout();
    header->addWidget(new QLabel("Agent", panel));
    header->addWidget(new QLabel("My terminal", panel));
    header->addStretch();
    layout->addLayout(header);
    auto *block = new QLabel(panel);
    block->setObjectName("stderrBlock");
    block->setText("› git status\nstderr  fatal: not a git repository\n! Exit 7");
    block->setWordWrap(true);
    layout->addWidget(block);
    term_ = new QTermWidget(0, panel);
    term_->setTerminalFont(QFont("JetBrains Mono", 11));
    term_->setColorScheme("Linux");
    layout->addWidget(term_, 1);
    return panel;
}

QWidget *BuilderWindow::makeErrors() {
    auto *panel = new QWidget(this);
    auto *layout = new QVBoxLayout(panel);
    auto *header = new QHBoxLayout();
    header->addWidget(new QLabel("Errors", panel));
    errorCount_ = new QLabel("1", panel);
    errorCount_->setObjectName("badge");
    header->addWidget(errorCount_);
    header->addStretch();
    layout->addLayout(header);
    errors_ = new QListWidget(panel);
    errors_->addItem("DB-OLLAMA-1  ·  Ollama  ·  The local model engine is not running.");
    errors_->setMaximumHeight(120);
    layout->addWidget(errors_);
    auto *fix = new QPushButton("Fix it", panel);
    fix->setObjectName("primary");
    layout->addWidget(fix, 0, Qt::AlignLeft);
    return panel;
}

QWidget *BuilderWindow::makeSettings() {
    auto *page = new QWidget;
    auto *layout = new QVBoxLayout(page);
    layout->addWidget(new QLabel("Settings", page));
    auto *mcp = new QPushButton("MCP", page);
    auto *connectBtn = new QPushButton("Connect Bot", page);
    mcp->setMinimumHeight(44);
    connectBtn->setMinimumHeight(44);
    connect(mcp, &QPushButton::clicked, this, [this]() { showPage("mcp"); });
    connect(connectBtn, &QPushButton::clicked, this, [this]() { showPage("connect"); });
    layout->addWidget(mcp);
    layout->addWidget(connectBtn);
    auto *mcpPage = new QLabel("Tools for Dank Builder\nFilesystem  Ready (starts when used)\nTerminal  Ready (starts when used)\nDesktop  Ready (starts when used)\nGit  Stopped\nFetch  Stopped", page);
    mcpPage->setObjectName("mcpPage");
    mcpPage->hide();
    auto *remote = new QWidget(page);
    remote->setObjectName("connectPage");
    auto *remoteLayout = new QVBoxLayout(remote);
    remoteLayout->addWidget(new QLabel("Connect Bot", remote));
    connectStatus_ = new QLabel("Bot Bridge Stopped", remote);
    connectStatus_->setObjectName("connectStatus");
    remoteLayout->addWidget(connectStatus_);
    remoteLayout->addWidget(new QLabel("Local MCP: http://127.0.0.1:8780/mcp", remote));
    auto *copies = new QHBoxLayout();
    copies->addWidget(new QPushButton("Copy MCP JSON", remote));
    copies->addWidget(new QPushButton("Copy Bot Invite", remote));
    copies->addWidget(new QPushButton("Copy URL", remote));
    remoteLayout->addLayout(copies);
    auto *cloud = new QPushButton("Cloud Link (HTTPS): Off", remote);
    cloud->setObjectName("cloudLink");
    cloud->setCheckable(true);
    remoteLayout->addWidget(cloud);
    auto *cloudCopies = new QHBoxLayout();
    cloudCopies->addWidget(new QPushButton("Copy Cloud MCP JSON", remote));
    cloudCopies->addWidget(new QPushButton("Copy Cloud Invite", remote));
    cloudCopies->addWidget(new QPushButton("Copy Cloud URL", remote));
    remoteLayout->addLayout(cloudCopies);
    remoteLayout->addWidget(new QPushButton("Disconnect / Rotate Token", remote));
    remoteLayout->addWidget(new QLabel("Remote access stays off until Cloud Link is turned on.", remote));
    remote->hide();
    layout->addWidget(mcpPage);
    layout->addWidget(remote);
    layout->addStretch();
    return page;
}

QWidget *BuilderWindow::makeCallBar() {
    callBar_ = new QWidget(this);
    callBar_->setObjectName("callBar");
    auto *layout = new QHBoxLayout(callBar_);
    layout->addWidget(new QLabel("In call  ·  Listening", callBar_));
    layout->addStretch();
    layout->addWidget(new QPushButton("Mute", callBar_));
    layout->addWidget(new QPushButton("Hang up", callBar_));
    callBar_->hide();
    return callBar_;
}

void BuilderWindow::applyTheme() {
    setStyleSheet(R"(
        QMainWindow, QWidget { background: #070708; color: #F2F2F3; font-family: Inter, Noto Sans; font-size: 14px; }
        #titleBar, #sidebar { background: #131314; }
        #appName { font-size: 18px; font-weight: 600; }
        #hero { background: qlineargradient(x1:0,y1:0,x2:1,y2:0, stop:0 #202021, stop:1 #16383B); border-radius: 20px; padding: 16px; }
        #heroTitle { font-size: 32px; font-weight: 700; }
        QPushButton { background: #202021; color: #F2F2F3; border: 0; border-radius: 12px; padding: 8px 16px; min-height: 44px; }
        QPushButton#primary { background: #3CC8D2; color: #070708; }
        QPushButton#nav { text-align: left; background: transparent; }
        QPushButton#nav:checked { background: #202021; color: #3CC8D2; }
        QPushButton#close:hover { background: #FF8F85; color: #070708; }
        QLineEdit, QPlainTextEdit { background: #202021; border: 1px solid #85858E; border-radius: 12px; padding: 8px; color: #F2F2F3; }
        #terminal { background: #070708; border: 1px solid #343438; border-radius: 16px; }
        #stderrBlock { background: #30201F; color: #FF8F85; border-left: 3px solid #FF8F85; padding: 12px; }
        #badge { background: #30201F; color: #FF8F85; border-radius: 8px; padding: 2px 8px; }
        #muted, #status { color: #A6A6AD; }
        #confirm, #callBar { background: #131314; border: 1px solid #343438; border-radius: 16px; }
    )");
}

void BuilderWindow::showPage(const QString &page) {
    page_ = page;
    if (page == "home" || page == "new chat") {
        pages_->setCurrentIndex(0);
    } else if (page == "chat") {
        pages_->setCurrentIndex(1);
    } else if (page == "settings" || page == "mcp" || page == "connect") {
        pages_->setCurrentIndex(2);
        auto *mcp = findChild<QLabel *>("mcpPage");
        auto *remote = findChild<QWidget *>("connectPage");
        if (mcp) mcp->setVisible(page == "mcp");
        if (remote) remote->setVisible(page == "connect");
        if (page == "connect" && connectStatus_) {
            connectStatus_->setText("Bot Bridge Ready");
        }
    } else if (page == "memory") {
        pages_->setCurrentIndex(3);
    } else if (page == "projects") {
        pages_->setCurrentIndex(4);
    }
}

void BuilderWindow::showState(const QString &state) {
    showPage(state == "call" || state == "compact" ? "chat" : page_);
    if (callBar_) callBar_->setVisible(state == "call");
    if (confirm_) confirm_->setVisible(state == "confirm");
    if (status_) {
        if (state == "call") status_->setText("Screen Off  ·  In call");
        else if (state == "active") status_->setText("Sharing screen  ·  Voice Off");
        else status_->setText("Screen Off  ·  Voice Off");
    }
    if (chat_ && state == "compact") {
        chat_->setPlainText("Compacting conversation…\nCompacted 42,000 → 8,000 tokens");
    }
    if (chat_ && state == "error") {
        chat_->setPlainText("The local model engine is not running.");
    }
    if (chat_ && state == "success") {
        chat_->setPlainText("Opened GitHub in Brave.");
    }
    if (chat_ && state == "loading") {
        chat_->setPlainText("Downloading qwen3.5:4b…");
    }
    if (errors_ && state == "empty") {
        errors_->clear();
        errors_->addItem("No errors");
        errorCount_->setText("0");
    }
}

bool BuilderWindow::saveShot(const QString &path) {
    QApplication::processEvents();
    return grab().save(path);
}

void BuilderWindow::mousePressEvent(QMouseEvent *event) {
    if (event->button() == Qt::LeftButton && titleBar_ && titleBar_->geometry().contains(event->pos())) {
        dragPos_ = event->globalPosition().toPoint();
        if (windowHandle()) windowHandle()->startSystemMove();
    }
    QMainWindow::mousePressEvent(event);
}

void BuilderWindow::mouseMoveEvent(QMouseEvent *event) {
    QMainWindow::mouseMoveEvent(event);
}

void BuilderWindow::mouseDoubleClickEvent(QMouseEvent *event) {
    if (titleBar_ && titleBar_->geometry().contains(event->pos())) {
        isMaximized() ? showNormal() : showMaximized();
    }
}

void BuilderWindow::changeEvent(QEvent *event) {
    QMainWindow::changeEvent(event);
}

void BuilderWindow::refreshWake() {
    if (!wakeButton_) return;
    wakeButton_->setText(botAwake_ ? "Bot Awake" : "Bot Wake-Up");
}

void BuilderWindow::toggleWake() {
    botAwake_ = !botAwake_;
    refreshWake();
    if (status_) {
        status_->setText(botAwake_ ? "Bot awake  ·  Screen Off" : "Screen Off  ·  Voice Off");
    }
}
