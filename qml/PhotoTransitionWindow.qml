import QtQuick
import QtQuick.Window
Window {
    id: window
    objectName: "originalPhotoTransition"
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowDoesNotAcceptFocus | Qt.WindowTransparentForInput
    color: "transparent"
    property url previousSource
    property url nextSource
    property int duration: 800
    property bool announced: false
    property bool pending: false
    PhotoTransition {
        id: photo
        anchors.fill: parent
        previousSource: window.previousSource
        nextSource: window.nextSource
        duration: window.duration
        onCompleted: bridge.command("transitionCompleted", "[]")
    }
    Timer {
        interval: 16; repeat: true; running: !window.announced || window.pending
        onTriggered: {
            if (!photo.ready) return
            if (!window.announced) { window.announced = true; bridge.command("transitionReady", "[]") }
            if (window.pending) { window.pending = false; photo.start() }
        }
    }
    function begin() { pending = true }
}
