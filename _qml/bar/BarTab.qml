import QtQuick
import ".."
import "../compositor"
import "../services"

/// One channel in the bar, by name.
///
///   visible on this output — flat fill, text-1 (text-2 on an unfocused
///                            output; accent while a focus session runs)
///   occupied               — text-2
///   empty                  — text-3
///   urgent                 — urgent
///
/// Unnamed workspaces show their index, and only while they are visible
/// or hold a window: niri always keeps an empty one at the end.
BarSlot {
    id: root

    /// Workspace entry from CompositorService.
    required property var workspace

    /// Whether the bar's output holds keyboard focus.
    property bool outputFocused: false

    readonly property bool _focusSession: root.workspace.active
        && root.outputFocused && NotificationService.focusActive

    visible: root.workspace.name !== "" || root.workspace.active
        || root.workspace.windowCount > 0
    text: root.workspace.label
    fontFamily: Theme.sansFont
    interactive: true
    selected: root.workspace.active
    color: root.workspace.urgent ? Theme.urgent
        : root._focusSession ? Theme.accent
        : root.workspace.active ? (root.outputFocused ? Theme.text1 : Theme.text2)
        : root.workspace.windowCount > 0 ? Theme.text2 : Theme.text3
    tooltip: {
        if (root._focusSession) return "focus session";
        const n = root.workspace.windowCount;
        return n === 0 ? "" : n + (n === 1 ? " window" : " windows");
    }
    onClicked: CompositorService.focusWorkspaceEntry(root.workspace)
}
