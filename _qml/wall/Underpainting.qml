import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import ".."
import "../compositor"
import "../services"

/// The painting on the wall, drained of colour.
///
/// Shown while the channel visible on this output has the "underpainting"
/// mode (settings.json), so colour can be judged against neutral grey. It
/// covers the wallpaper with a grey rendition of the same painting.
///
/// The consumer provides the images: the file `groundFile` names a
/// directory holding panel.jpg and ultrawide.jpg. Without it nothing is
/// shown. On niri the consumer also places the "garden-underpainting"
/// namespace within the backdrop, like the wallpaper, so that the picture
/// stays still while channels slide over it.
PanelWindow {
    id: root

    /// Output name. Not read from `screen`, which changes as the window
    /// is mapped and unmapped and would loop back into `visible`.
    required property string output

    readonly property string groundFile: (Quickshell.env("XDG_STATE_HOME")
        || (Quickshell.env("HOME") + "/.local/state")) + "/garden/underpainting"

    property string _dir: ""

    readonly property string _channel:
        CompositorService.outputState(root.output)?.active?.name ?? ""
    readonly property bool _wanted: root._dir !== ""
        && ModeService.modesFor(root._channel).includes("underpainting")

    /// Unmapped for a moment when the painting changes: surfaces on the
    /// background layer stack in the order they were mapped, and the new
    /// wallpaper was mapped after this one.
    property bool _remapping: false

    visible: !root._remapping && (root._wanted || picture.opacity > 0)

    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    mask: Region {}

    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    WlrLayershell.namespace: "garden-underpainting"

    FileView {
        path: root.groundFile
        watchChanges: true
        printErrors: false
        onLoaded: {
            const dir = text().trim();
            if (dir === root._dir) return;
            root._dir = dir;
            root._remapping = true;
            remap.restart();
        }
        onFileChanged: reload()
    }

    Timer {
        id: remap
        interval: 50
        onTriggered: root._remapping = false
    }

    Image {
        id: picture
        anchors.fill: parent
        source: root._dir === "" ? "" : "file://" + root._dir
            + (root.width > 2 * root.height ? "/ultrawide.jpg" : "/panel.jpg")
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        opacity: root._wanted && status === Image.Ready ? 1 : 0

        Behavior on opacity {
            NumberAnimation { duration: Theme.motionBase; easing.type: Easing.OutCubic }
        }
    }
}
