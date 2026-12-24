use super::*;
cpp! {{
 #include "ui/native_controls.hpp"
 #include "ui/native_runtime.hpp"
}}
pub fn settings_op(bridge: *mut std::ffi::c_void, request: &Value) -> Value {
    let request = QString::from(request.to_string());
    let result = cpp!(unsafe [bridge as "QObject*",request as "QString"] -> QString as "QString" {
     if(bridge)originalBridge=bridge;
     auto r=originalSettings.op(QJsonDocument::fromJson(request.toUtf8()).object());return QString::fromUtf8(QJsonDocument(QJsonArray{r}).toJson(QJsonDocument::Compact));
    });
    serde_json::from_str::<Value>(&result.to_string())
        .ok()
        .and_then(|v| v[0].clone().into())
        .unwrap_or(Value::Null)
}

pub fn runtime_op(request: &Value) -> Value {
    let request = QString::from(request.to_string());
    let result = cpp!(unsafe [request as "QString"] -> QString as "QString" {auto value=originalRuntime(QJsonDocument::fromJson(request.toUtf8()).object());return QString::fromUtf8(QJsonDocument(QJsonArray{value}).toJson(QJsonDocument::Compact));});
    serde_json::from_str::<Value>(&result.to_string())
        .ok()
        .map(|v| v[0].clone())
        .unwrap_or(Value::Null)
}

pub fn post(name: &str, args: &Value) {
    let name = QString::from(name);
    let args = QString::from(args.to_string());
    cpp!(unsafe [name as "QString",args as "QString"] {originalPost(name,QJsonDocument::fromJson(args.toUtf8()).array());});
}
