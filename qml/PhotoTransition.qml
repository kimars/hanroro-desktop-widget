import QtQuick
Item {
    id:root
    property url previousSource
    property url nextSource
    property int duration:800
    readonly property bool ready:oldImage.status===Image.Ready&&newImage.status===Image.Ready
    signal completed()
    function start(){fade.restart()}
    Image {id:oldImage;anchors.fill:parent;source:root.previousSource;asynchronous:true;fillMode:Image.PreserveAspectCrop;mipmap:true}
    Image {id:newImage;objectName:"incomingPhoto";anchors.fill:parent;source:root.nextSource;asynchronous:true;fillMode:Image.PreserveAspectCrop;mipmap:true;opacity:0}
    NumberAnimation {id:fade;target:newImage;property:"opacity";from:0;to:1;duration:root.duration;easing.type:Easing.InOutSine;onFinished:root.completed()}
}
