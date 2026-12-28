// DankOS Spawn SDDM login theme — Spawn charcoal-gray palette.
// Works with SDDM 0.20+ on Qt 6 (Plasma 6). Uses only QtQuick and
// QtQuick.Controls, so no extra Qt modules are needed.
import QtQuick
import QtQuick.Controls

Rectangle {
    id: root
    width: Screen.width > 0 ? Screen.width : 1920
    height: Screen.height > 0 ? Screen.height : 1080
    color: config.colorBackground || "#070708"

    readonly property color surface: config.colorSurface || "#131314"
    readonly property color raised: config.colorRaised || "#202021"
    readonly property color borderColor: config.colorBorder || "#262626"
    readonly property color textColor: config.colorText || "#FAFAFA"
    readonly property color muted: config.colorMuted || "#9CA3AF"
    readonly property color accent: config.colorAccent || "#3CC8D2"
    readonly property color accentAlt: config.colorAccentAlt || "#719DEF"
    readonly property color errorColor: config.colorError || "#EF4444"
    readonly property string uiFont: config.fontFamily || "Noto Sans"
    readonly property real uiScale: Math.max(0.75, Math.min(2.5, height / 1080))

    property bool loginFailed: false
    // SDDM's user model exposes "count"; stay safe if it is missing.
    readonly property int userCount: (userModel && userModel.count !== undefined) ? userModel.count : 0

    Image {
        anchors.fill: parent
        source: Qt.resolvedUrl(config.background || "background.png")
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }

    Column {
        id: loginColumn
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: -10 * root.uiScale
        spacing: 14 * root.uiScale
        width: 380 * root.uiScale

        Image {
            id: logo
            anchors.horizontalCenter: parent.horizontalCenter
            source: Qt.resolvedUrl(config.logo || "dankos-logo.png")
            fillMode: Image.PreserveAspectFit
            width: 110 * root.uiScale
            height: 200 * root.uiScale
            smooth: true
            mipmap: true
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "DankOS"
            color: root.textColor
            font.family: root.uiFont
            font.weight: Font.DemiBold
            font.pixelSize: 34 * root.uiScale
            font.letterSpacing: 6 * root.uiScale
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "SHARD WORKS STUDIOS"
            color: root.accent
            font.family: root.uiFont
            font.weight: Font.Medium
            font.pixelSize: 12 * root.uiScale
            font.letterSpacing: 4 * root.uiScale
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 64 * root.uiScale
            height: 2
            color: root.accent
            radius: 1
        }

        Item { width: 1; height: 10 * root.uiScale }

        // Login card
        Rectangle {
            id: card
            anchors.horizontalCenter: parent.horizontalCenter
            width: parent.width
            height: cardColumn.implicitHeight + 40 * root.uiScale
            radius: 14 * root.uiScale
            color: root.surface
            border.color: root.borderColor
            border.width: 1

            Column {
                id: cardColumn
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 20 * root.uiScale
                spacing: 12 * root.uiScale

                // Username: pick from the user list, or type when the list is hidden
                ComboBox {
                    id: userCombo
                    visible: root.userCount > 0
                    width: parent.width
                    height: 44 * root.uiScale
                    model: userModel
                    textRole: "name"
                    currentIndex: {
                        for (let i = 0; i < root.userCount; i++) {
                            if (userModel.data(userModel.index(i, 0), Qt.DisplayRole) === userModel.lastUser)
                                return i
                        }
                        return 0
                    }
                    font.family: root.uiFont
                    font.pixelSize: 16 * root.uiScale
                    contentItem: Text {
                        leftPadding: 14 * root.uiScale
                        text: userCombo.displayText
                        color: root.textColor
                        font: userCombo.font
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                    }
                    background: Rectangle {
                        radius: 8 * root.uiScale
                        color: root.raised
                        border.color: userCombo.activeFocus ? root.accent : root.borderColor
                        border.width: userCombo.activeFocus ? 2 : 1
                    }
                    popup: Popup {
                        y: userCombo.height + 4
                        width: userCombo.width
                        padding: 4
                        contentItem: ListView {
                            clip: true
                            implicitHeight: contentHeight
                            model: userCombo.popup.visible ? userCombo.delegateModel : null
                            currentIndex: userCombo.highlightedIndex
                        }
                        background: Rectangle {
                            radius: 8 * root.uiScale
                            color: root.raised
                            border.color: root.borderColor
                        }
                    }
                    delegate: ItemDelegate {
                        width: userCombo.width - 8
                        height: 38 * root.uiScale
                        contentItem: Text {
                            text: model.name
                            color: root.textColor
                            font: userCombo.font
                            verticalAlignment: Text.AlignVCenter
                            leftPadding: 10 * root.uiScale
                        }
                        background: Rectangle {
                            radius: 6 * root.uiScale
                            color: highlighted ? root.borderColor : "transparent"
                        }
                        highlighted: userCombo.highlightedIndex === index
                    }
                }

                TextField {
                    id: userField
                    visible: root.userCount === 0
                    width: parent.width
                    height: 44 * root.uiScale
                    placeholderText: qsTr("Username")
                    placeholderTextColor: root.muted
                    color: root.textColor
                    font.family: root.uiFont
                    font.pixelSize: 16 * root.uiScale
                    leftPadding: 14 * root.uiScale
                    selectByMouse: true
                    background: Rectangle {
                        radius: 8 * root.uiScale
                        color: root.raised
                        border.color: userField.activeFocus ? root.accent : root.borderColor
                        border.width: userField.activeFocus ? 2 : 1
                    }
                    Keys.onReturnPressed: passwordField.forceActiveFocus()
                    Keys.onEnterPressed: passwordField.forceActiveFocus()
                }

                TextField {
                    id: passwordField
                    width: parent.width
                    height: 44 * root.uiScale
                    placeholderText: qsTr("Password")
                    placeholderTextColor: root.muted
                    echoMode: TextInput.Password
                    passwordCharacter: "\u2022"
                    color: root.textColor
                    font.family: root.uiFont
                    font.pixelSize: 16 * root.uiScale
                    leftPadding: 14 * root.uiScale
                    selectByMouse: true
                    background: Rectangle {
                        radius: 8 * root.uiScale
                        color: root.raised
                        border.color: passwordField.activeFocus ? root.accent : root.borderColor
                        border.width: passwordField.activeFocus ? 2 : 1
                    }
                    Keys.onReturnPressed: root.doLogin()
                    Keys.onEnterPressed: root.doLogin()
                    onTextEdited: root.loginFailed = false
                }

                Row {
                    width: parent.width
                    spacing: 12 * root.uiScale

                    ComboBox {
                        id: sessionCombo
                        width: parent.width - loginButton.width - parent.spacing
                        height: 44 * root.uiScale
                        model: sessionModel
                        textRole: "name"
                        font.family: root.uiFont
                        font.pixelSize: 14 * root.uiScale
                        contentItem: Text {
                            leftPadding: 14 * root.uiScale
                            text: sessionCombo.currentIndex >= 0 ? sessionCombo.textAt(sessionCombo.currentIndex) : ""
                            color: root.muted
                            font: sessionCombo.font
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                        }
                        background: Rectangle {
                            radius: 8 * root.uiScale
                            color: root.raised
                            border.color: sessionCombo.activeFocus ? root.accent : root.borderColor
                            border.width: sessionCombo.activeFocus ? 2 : 1
                        }
                        popup: Popup {
                            y: sessionCombo.height + 4
                            width: sessionCombo.width
                            padding: 4
                            contentItem: ListView {
                                clip: true
                                implicitHeight: contentHeight
                                model: sessionCombo.popup.visible ? sessionCombo.delegateModel : null
                                currentIndex: sessionCombo.highlightedIndex
                            }
                            background: Rectangle {
                                radius: 8 * root.uiScale
                                color: root.raised
                                border.color: root.borderColor
                            }
                        }
                        delegate: ItemDelegate {
                            width: sessionCombo.width - 8
                            height: 36 * root.uiScale
                            contentItem: Text {
                                text: model.name
                                color: root.textColor
                                font: sessionCombo.font
                                verticalAlignment: Text.AlignVCenter
                                leftPadding: 10 * root.uiScale
                            }
                            background: Rectangle {
                                radius: 6 * root.uiScale
                                color: highlighted ? root.borderColor : "transparent"
                            }
                            highlighted: sessionCombo.highlightedIndex === index
                        }
                    }

                    Button {
                        id: loginButton
                        width: 120 * root.uiScale
                        height: 44 * root.uiScale
                        text: qsTr("Log In")
                        font.family: root.uiFont
                        font.pixelSize: 15 * root.uiScale
                        font.weight: Font.DemiBold
                        contentItem: Text {
                            text: loginButton.text
                            color: root.color
                            font: loginButton.font
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 8 * root.uiScale
                            color: loginButton.down ? root.accentAlt
                                 : (loginButton.hovered || loginButton.activeFocus ? root.accentAlt : root.accent)
                            border.color: loginButton.activeFocus ? root.textColor : "transparent"
                            border.width: loginButton.activeFocus ? 2 : 0
                        }
                        onClicked: root.doLogin()
                    }
                }

                Text {
                    id: message
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    color: root.loginFailed ? root.errorColor : root.muted
                    font.family: root.uiFont
                    font.pixelSize: 13 * root.uiScale
                    text: root.loginFailed ? qsTr("Login failed. Check your password.") : ""
                    visible: text.length > 0
                }

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    visible: typeof keyboard !== "undefined" && keyboard !== null && keyboard.capsLock
                    text: qsTr("Caps Lock is on")
                    color: root.accentAlt
                    font.family: root.uiFont
                    font.pixelSize: 13 * root.uiScale
                }
            }
        }
    }

    // Power buttons
    Row {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 24 * root.uiScale
        spacing: 10 * root.uiScale

        Repeater {
            model: [
                { label: qsTr("Sleep"), action: "suspend", enabled: sddm.canSuspend },
                { label: qsTr("Restart"), action: "reboot", enabled: sddm.canReboot },
                { label: qsTr("Shut Down"), action: "poweroff", enabled: sddm.canPowerOff }
            ]

            Button {
                id: powerButton
                required property var modelData
                visible: modelData.enabled
                height: 38 * root.uiScale
                text: modelData.label
                font.family: root.uiFont
                font.pixelSize: 14 * root.uiScale
                contentItem: Text {
                    text: powerButton.text
                    color: powerButton.hovered || powerButton.activeFocus ? root.accent : root.muted
                    font: powerButton.font
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    leftPadding: 14 * root.uiScale
                    rightPadding: 14 * root.uiScale
                }
                background: Rectangle {
                    radius: 8 * root.uiScale
                    color: root.surface
                    border.color: powerButton.hovered || powerButton.activeFocus ? root.accent : root.borderColor
                    border.width: 1
                }
                onClicked: {
                    if (modelData.action === "suspend") sddm.suspend()
                    else if (modelData.action === "reboot") sddm.reboot()
                    else if (modelData.action === "poweroff") sddm.powerOff()
                }
            }
        }
    }

    // Clock
    Column {
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.margins: 24 * root.uiScale
        spacing: 2

        Text {
            id: clockTime
            color: root.textColor
            font.family: root.uiFont
            font.weight: Font.Light
            font.pixelSize: 30 * root.uiScale
            text: Qt.formatTime(clock.now, "h:mm AP")
        }
        Text {
            color: root.muted
            font.family: root.uiFont
            font.pixelSize: 14 * root.uiScale
            text: Qt.formatDate(clock.now, "dddd, MMMM d")
        }
    }

    Timer {
        id: clock
        property date now: new Date()
        interval: 1000
        running: true
        repeat: true
        onTriggered: now = new Date()
    }

    function currentUser() {
        if (root.userCount > 0)
            return userCombo.currentText
        return userField.text
    }

    property bool sessionPicked: false

    function pickPlasmaSession() {
        if (root.sessionPicked || sessionProbe.count === 0)
            return
        var found = -1
        for (var i = 0; i < sessionProbe.count; i++) {
            var item = sessionProbe.itemAt(i)
            if (item && item.sessionFile.split("/").pop() === "plasma.desktop") {
                found = i
                break
            }
        }
        if (found < 0)
            found = sessionModel.lastIndex
        if (found >= 0)
            sessionCombo.currentIndex = found
        root.sessionPicked = true
    }

    Repeater {
        id: sessionProbe
        model: sessionModel
        Item {
            property string sessionFile: model.file !== undefined ? String(model.file) : ""
        }
        onItemAdded: Qt.callLater(root.pickPlasmaSession)
    }

    function doLogin() {
        var name = root.currentUser()
        if (!name || name.length === 0) {
            userField.forceActiveFocus()
            return
        }
        root.loginFailed = false
        sddm.login(name, passwordField.text, sessionCombo.currentIndex)
    }

    Component.onCompleted: {
        if (root.userCount === 0)
            userField.forceActiveFocus()
        else
            passwordField.forceActiveFocus()
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.loginFailed = true
            passwordField.text = ""
            passwordField.forceActiveFocus()
        }
        function onLoginSucceeded() {
            root.loginFailed = false
        }
    }
}
