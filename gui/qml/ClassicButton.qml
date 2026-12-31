import QtQuick

Rectangle {
    id: btn
    property string text: ""
    property bool checkable: false
    property bool checked: false
    property bool bold: false
    property int minWidth: 56

    signal clicked()

    readonly property bool pressed: ma.pressed || (checkable && checked)

    implicitWidth: Math.max(minWidth, label.implicitWidth + 18)
    implicitHeight: 24
    color: pressed ? "#b5b0a6" : "#d4d0c8"
    radius: 0

    // Outer top/left bevel
    Rectangle {
        anchors.top: parent.top; anchors.left: parent.left; anchors.right: parent.right
        height: 1; color: btn.pressed ? "#404040" : "#ffffff"
    }
    Rectangle {
        anchors.top: parent.top; anchors.left: parent.left; anchors.bottom: parent.bottom
        width: 1; color: btn.pressed ? "#404040" : "#ffffff"
    }
    // Inner top/left bevel
    Rectangle {
        anchors.top: parent.top; anchors.topMargin: 1
        anchors.left: parent.left; anchors.leftMargin: 1
        anchors.right: parent.right; anchors.rightMargin: 1
        height: 1; color: btn.pressed ? "#808080" : "#ece9d8"
    }
    Rectangle {
        anchors.top: parent.top; anchors.topMargin: 1
        anchors.left: parent.left; anchors.leftMargin: 1
        anchors.bottom: parent.bottom; anchors.bottomMargin: 1
        width: 1; color: btn.pressed ? "#808080" : "#ece9d8"
    }
    // Inner bottom/right bevel
    Rectangle {
        anchors.bottom: parent.bottom; anchors.bottomMargin: 1
        anchors.left: parent.left; anchors.leftMargin: 1
        anchors.right: parent.right; anchors.rightMargin: 1
        height: 1; color: btn.pressed ? "#dfdfdf" : "#808080"
    }
    Rectangle {
        anchors.top: parent.top; anchors.topMargin: 1
        anchors.right: parent.right; anchors.rightMargin: 1
        anchors.bottom: parent.bottom; anchors.bottomMargin: 1
        width: 1; color: btn.pressed ? "#dfdfdf" : "#808080"
    }
    // Outer bottom/right bevel
    Rectangle {
        anchors.bottom: parent.bottom; anchors.left: parent.left; anchors.right: parent.right
        height: 1; color: btn.pressed ? "#ffffff" : "#404040"
    }
    Rectangle {
        anchors.top: parent.top; anchors.right: parent.right; anchors.bottom: parent.bottom
        width: 1; color: btn.pressed ? "#ffffff" : "#404040"
    }

    Text {
        id: label
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: btn.pressed ? 1 : 0
        anchors.verticalCenterOffset: btn.pressed ? 1 : 0
        text: btn.text
        color: btn.enabled ? "#000000" : "#777777"
        font.family: "sans-serif"
        font.pixelSize: 11
        font.bold: btn.bold
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        enabled: btn.enabled
        onClicked: btn.clicked()
    }
}
