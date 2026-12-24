// DankOS Edition A — Calamares install slideshow (Spawn game app palette).
import QtQuick 2.0

Rectangle {
    anchors.fill: parent
    color: "#070708"

    Column {
        anchors.centerIn: parent
        spacing: 12

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Installing DankOS"
            color: "#FAFAFA"
            font.pixelSize: 32
            font.bold: true
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Shard Works Studios — Limine + Btrfs + KDE Plasma 6"
            color: "#719DEF"
            font.pixelSize: 15
        }
    }

    Rectangle {
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        height: 4
        color: "#3CC8D2"
    }
}
