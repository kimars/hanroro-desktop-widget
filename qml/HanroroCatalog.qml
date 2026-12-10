import QtQuick
import QtQuick.Controls
import QtQuick.Window
WidgetFrame {
    id:root;widgetKey:"hanroro";title:"한로로 음악";width:340;height:440
    property var selectedAlbum:null
    property string filter:"전체"
    readonly property bool hasPlayer:bridge.hanroroPlayerUrl.length>0
    readonly property var albums:bridge.hanroroAlbums
    StyledCard {anchors.fill:parent;fill:root.cardPalette.surface;stroke:root.cardPalette.dark?"#304d5250":"#80ffffff";rounding:24}
    Text {x:20;y:18;text:root.selectedAlbum?root.selectedAlbum.title:"한로로";width:245;elide:Text.ElideRight;color:root.cardPalette.ink;font.family:bridge.uiFont;font.pixelSize:23;font.weight:Font.Bold}
    IconButton {x:284;y:12;icon:root.selectedAlbum?"previous":"music";label:root.selectedAlbum?"앨범 목록":"한로로 음악";ink:root.cardPalette.ink;onClicked:root.selectedAlbum=null}
    Row {x:20;y:56;spacing:8;visible:!root.selectedAlbum&&!root.hasPlayer
        Repeater {model:["전체","싱글","EP"]
            Rectangle {required property string modelData;width:66;height:29;radius:14;color:root.filter===modelData?root.cardPalette.ink:"transparent";border.color:root.cardPalette.muted;border.width:.5
                Text {anchors.centerIn:parent;text:parent.modelData;color:root.filter===parent.modelData?root.cardPalette.surface:root.cardPalette.muted;font.family:bridge.uiFont;font.pixelSize:12}
                MouseArea {anchors.fill:parent;cursorShape:Qt.PointingHandCursor;onClicked:root.filter=parent.modelData}
            }
        }
    }
    Loader {x:18;y:54;width:304;height:204;active:root.hasPlayer&&root.visible&&Window.window!==null&&Window.window.visible;source:active?"LibraryPlayer.qml":""}
    IconButton {x:278;y:260;visible:root.hasPlayer;icon:"close";label:"재생 닫기";ink:root.cardPalette.ink;onClicked:bridge.stopHanroro()}
    ListView {id:list;x:18;y:root.hasPlayer?306:root.selectedAlbum?112:98;width:304;height:root.height-y-16;clip:true;spacing:6
        model:root.selectedAlbum?root.selectedAlbum.tracks:root.albums.filter(function(a){return root.filter==="전체"||a.type===root.filter})
        ScrollBar.vertical:ScrollBar {policy:ScrollBar.AsNeeded}
        delegate:Rectangle {
            required property var modelData
            width:list.width;height:root.selectedAlbum?54:76;radius:12;color:rowMouse.containsMouse?(root.cardPalette.dark?"#18ffffff":"#10000000"):"transparent"
            Image {x:4;y:8;width:60;height:60;source:root.selectedAlbum?"":modelData.cover;visible:!root.selectedAlbum;fillMode:Image.PreserveAspectFit;asynchronous:true}
            Text {x:root.selectedAlbum?10:76;y:root.selectedAlbum?9:15;width:root.selectedAlbum?232:216;text:modelData.title;elide:Text.ElideRight;color:root.cardPalette.ink;font.family:bridge.uiFont;font.pixelSize:14;font.weight:Font.DemiBold}
            Text {x:root.selectedAlbum?10:76;y:root.selectedAlbum?31:40;width:220;text:root.selectedAlbum?(modelData.duration||""):(modelData.date+" / "+modelData.type+" / "+modelData.trackSummary);elide:Text.ElideRight;color:root.cardPalette.muted;font.family:bridge.uiFont;font.pixelSize:11}
            MouseArea {id:rowMouse;anchors.fill:parent;hoverEnabled:true;cursorShape:Qt.PointingHandCursor;onClicked:{if(root.selectedAlbum)bridge.playHanroro(modelData.id);else root.selectedAlbum=modelData}}
            IconButton {x:254;y:root.selectedAlbum?8:20;width:40;height:38;icon:"play";enabled:root.selectedAlbum?!!modelData.video:!!modelData.tracks[0].video;opacity:enabled?1:.3;label:enabled?"재생":"공식 영상 미연결";ink:root.cardPalette.ink;onClicked:{if(root.selectedAlbum)bridge.playHanroro(modelData.id);else bridge.playHanroro(modelData.tracks[0].id)}}
        }
    }
    Text {x:20;y:root.hasPlayer?266:57;width:250;visible:!!root.selectedAlbum;text:root.selectedAlbum?(root.selectedAlbum.date+" / "+root.selectedAlbum.type+" / "+root.selectedAlbum.trackSummary):"";color:root.cardPalette.muted;font.family:bridge.uiFont;font.pixelSize:12}
    Text {x:20;y:root.hasPlayer?287:81;width:250;visible:!!root.selectedAlbum;text:root.selectedAlbum?root.selectedAlbum.artist:"";elide:Text.ElideRight;color:root.cardPalette.muted;font.family:bridge.uiFont;font.pixelSize:11}
}
