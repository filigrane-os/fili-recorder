// The picture of a screen recording, inside the window. Loaded only while one is watched: QtMultimedia and its decoder
// cost nothing to someone who only listens.
import QtQuick
import QtMultimedia
import Fili.UI

Rectangle {
    id: pane
    required property string path
    readonly property bool paused: media.playbackState !== MediaPlayer.PlayingState
    readonly property real position: media.position / 1000
    readonly property real duration: media.duration / 1000
    signal failed(string why)

    function toggle() {
        paused ? media.play() : media.pause();
    }
    function seek(seconds) {
        media.position = Math.max(0, Math.min(media.duration, seconds * 1000));
    }

    color: FiliTheme.backgroundDeep

    VideoOutput {
        id: picture
        anchors.fill: parent
    }
    MediaPlayer {
        id: media
        videoOutput: picture
        audioOutput: AudioOutput {}
        onErrorOccurred: (error, why) => pane.failed(why)
    }
    // The list underneath must not receive the clicks
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onClicked: pane.toggle()
        onWheel: wheel => wheel.accepted = true
    }
    Text {
        id: problem
        anchors.centerIn: parent
        width: parent.width - 2 * FiliTheme.margin
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        text: media.errorString
        visible: text !== ""
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.size
        color: FiliTheme.textSecondary
    }
    Component.onCompleted: {
        media.source = "file://" + pane.path.split("/").map(encodeURIComponent).join("/");
        media.play();
    }
}
