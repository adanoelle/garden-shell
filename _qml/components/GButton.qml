import QtQuick
import ".."

/// A labelled action button.
///
/// Usage:
///   GButton { label: "Save"; onClicked: doSave() }
///   GButton { label: "Delete"; danger: true; onClicked: doDelete() }
///   GButton { label: "Apply"; active: isActive; onClicked: doApply() }
///
/// Variants:
///   danger: true  — urgent border on hover
///   active: true  — flat fill, accent outline (primary/confirm action)
Rectangle {
    id: root

    property string label: ""
    property bool danger: false
    property bool active: false
    signal clicked()

    width: _label.width + 24
    height: 28
    color: area.pressed ? Theme.text1 : root.active ? Theme.baseHl : Theme.base
    border.color: area.containsMouse
        ? (root.danger ? Theme.urgent : Theme.text3)
        : root.active ? Theme.accent : Theme.border
    border.width: 1

    Text {
        id: _label
        anchors.centerIn: parent
        text: root.label
        color: area.pressed ? Theme.baseDeep : root.active ? Theme.text1 : Theme.text2
        font.family: Theme.sansFont
        font.pixelSize: Theme.fontBody
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
