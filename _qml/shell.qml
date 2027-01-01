import Quickshell
import Quickshell.Wayland
import "bar"
import "compositor"
import "lock"
import "notifications"
import "osd"
import "overlays"
import "panels"
import "services"
import "wall"

/// Garden Shell — root entry point.
///
/// Creates a Bar instance for each connected screen and instantiates
/// overlay windows (launcher, channel switcher). Singletons
/// (Theme, CompositorService, NiriAdapter, ConfigService, HookService,
/// ModeService) are auto-loaded by Quickshell from their pragma
/// Singleton declarations.
ShellRoot {
    // Force singleton instantiation — QML singletons are lazy, so we
    // reference each one to ensure event streams and IPC handlers start.
    property var _hooks: HookService
    property var _niri: NiriAdapter
    property var _config: ConfigService
    property var _mode: ModeService
    property var _audio: AudioService
    property var _brightness: BrightnessService
    property var _battery: BatteryService
    property var _network: NetworkService
    property var _bluetooth: BluetoothService
    property var _notifications: NotificationService
    property var _screenshot: ScreenshotService

    Variants {
        model: Quickshell.screens

        Bar {
            required property var modelData
            screen: modelData
        }
    }

    // The grey rendition of the wallpaper, on channels that ask for it.
    Variants {
        model: Quickshell.screens

        Underpainting {
            required property var modelData
            screen: modelData
            output: modelData.name
        }
    }

    // Overlays (hidden until toggled via IPC).
    Launcher {}
    ChannelSwitcher {}
    Settings {}
    NotificationCenter {}
    PowerMenu {}

    // Non-modal windows (no focus grab, exclusiveZone 0).
    NotificationPopups {}
    Osd {}

    // Anchored panels (click-outside dismiss, pointer-only).
    TrayPanel {}
    NetworkPanel {}
    BluetoothPanel {}

    // Session lock (WlSessionLock — inert until HookService.lockRequested).
    LockScreen {}
}
