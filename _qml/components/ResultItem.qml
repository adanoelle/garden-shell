import QtQuick
import ".."

/// Single row in any result or channel list.
///
/// Usage:
///   ResultItem {
///       primary:   "research"
///       secondary: "[channel]"
///       selected:  listView.currentIndex === index
///       onActivated: listView.currentIndex = index
///   }
Item {
    id: root

    property string primary: ""
    property string secondary: ""
    property bool selected: false
    signal activated()

    width: parent.width
    height: 28

    Rectangle {
        anchors.fill: parent
        color: root.selected ? Theme.baseHl : "transparent"
        border.width: area.containsMouse && !root.selected ? 1 : 0
        border.color: Theme.border
    }

    Text {
        anchors.left: parent.left
        anchors.leftMargin: 12
        anchors.right: _secondary.left
        anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        text: root.primary
        color: Theme.text1
        font.family: Theme.sansFont
        font.pixelSize: Theme.fontBody
        elide: Text.ElideRight
    }

    Text {
        id: _secondary
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        text: root.secondary
        color: Theme.text3
        font.family: Theme.monoFont
        font.pixelSize: Theme.fontMeta
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.activated()
    }
}
