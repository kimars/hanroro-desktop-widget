import QtQuick
import QtWebEngine
WebEngineView {
    id:player;objectName:"inlineOfficialPlayer"
    url:bridge.hanroroPlayerUrl
    backgroundColor:"#151a18"
    settings.playbackRequiresUserGesture:false
    onJavaScriptConsoleMessage:function(level,message,lineNumber,sourceID){
        if(message.indexOf("HANRORO_STATE:")===0)bridge.hanroroPlaybackState(message.substring(14))
        if(message.indexOf("HANRORO_ERROR:")===0)bridge.hanroroPlaybackError(message.substring(14))
    }
    onLoadingChanged:function(request){if(request.status===WebEngineView.LoadSucceededStatus)bridge.hanroroBrowserReady();if(request.status===WebEngineView.LoadFailedStatus)bridge.hanroroPlaybackError("network")}
    onNewWindowRequested:function(request){bridge.hanroroPlaybackError("external")}
    Connections {target:bridge;function onHanroroControl(action,value){player.runJavaScript("control("+JSON.stringify(action)+","+JSON.stringify(value)+")")}}
}
