import QtQuick
import QtQuick.Window
Window {
    id: root
    objectName: "originalRoot"
    visible: true
    width: 1440
    height: 810
    title: "한로로 바탕화면 위젯 · 미리보기"
    color: "#e6e7e5"
    property bool desktopActive: false
    Scene { anchors.fill: parent; layerRole: root.desktopActive ? "overlay" : "preview" }
    Window {
        objectName: "originalBackground"
        transientParent: null
        flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowDoesNotAcceptFocus
        visible: root.desktopActive && bridge.state.backgroundMode === "video"
        x: root.screen.virtualX
        y: root.screen.virtualY
        width: root.screen.width
        height: root.screen.height
        Scene { anchors.fill: parent; layerRole: "background" }
    }
    Timer { interval: 16; repeat: true; running: true; onTriggered: bridge.poll() }
}
