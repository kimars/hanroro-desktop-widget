import QtQuick
import QtMultimedia
Item {
    id: host
    objectName: "inlineOfficialPlayer"
    Rectangle { anchors.fill: parent; color: "#151a18" }
    Image { anchors.fill: parent; source: bridge.albumCover; fillMode: Image.PreserveAspectFit; visible: !player.hasVideo }
    MediaPlayer {
        id: player
        source: bridge.hanroroPlayerUrl
        videoOutput: video
        audioOutput: AudioOutput { volume: bridge.state.volume === undefined ? 0.6 : bridge.state.volume }
        onSourceChanged: { if (source.toString().length) play() }
        onMediaStatusChanged: { if (mediaStatus === MediaPlayer.LoadedMedia) { play(); bridge.hanroroBrowserReady() } }
        onPlaybackStateChanged: host.report()
        onPositionChanged: host.report()
        onDurationChanged: host.report()
        onErrorOccurred: function(error, message) { bridge.hanroroPlaybackError(message) }
    }
    VideoOutput { id: video; anchors.fill: parent; fillMode: VideoOutput.PreserveAspectFit }
    function report() { bridge.hanroroPlaybackState(JSON.stringify({playing: player.playbackState === MediaPlayer.PlayingState, position: player.position, duration: player.duration})) }
    Connections {
        target: bridge
        function onHanroroControl(action, value) {
            if (action === "toggle") { if (player.playbackState === MediaPlayer.PlayingState) player.pause(); else { if (player.position >= player.duration) player.position = 0; player.play() } }
            if (action === "seek") player.position = Math.max(0, Math.min(1, value)) * player.duration
        }
    }
}
