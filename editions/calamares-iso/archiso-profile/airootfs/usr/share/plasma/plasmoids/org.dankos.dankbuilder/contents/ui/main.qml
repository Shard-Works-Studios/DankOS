import QtQuick
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore

PlasmoidItem {
    preferredRepresentation: compactRepresentation
    compactRepresentation: MouseArea {
        anchors.fill: parent
        onClicked: Qt.openUrlExternally("dank-builder://open")
        Image {
            anchors.centerIn: parent
            width: 22
            height: 22
            source: "dank-builder"
        }
    }
}
